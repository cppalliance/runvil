//! Deterministic `RVSUITE1` payload writer.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::GzEncoder;
use sha2::{Digest, Sha256};

use crate::format::{FORMAT_VERSION, Trailer, hex_encode, sha256_bytes};
use crate::{ComponentArchive, ComponentId, PayloadError, PayloadManifest, TargetPlatform};

/// Metadata describing a Suite payload to pack.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PayloadMetadata {
    /// Suite version string (for example `0.3.1`).
    pub version: String,
    /// Whether this installer uses nightly naming.
    pub nightly: bool,
    /// Target platform for this payload.
    pub platform: TargetPlatform,
}

/// One component directory (or metadata-only component) to pack into a payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComponentInput {
    /// Component identifier.
    pub id: ComponentId,
    /// Optional staging directory whose relative tree belongs to this component.
    pub source_dir: Option<PathBuf>,
}

/// Writes a standalone `payload.rvsuite` file (`payload_offset == 0`) and returns
/// the generated [`PayloadManifest`].
///
/// # Errors
///
/// Returns an error if any staged source file cannot be read or the output file
/// cannot be created or written.
pub fn write_payload_file(
    metadata: &PayloadMetadata,
    components: &[ComponentInput],
    output: &Path,
) -> Result<PayloadManifest, PayloadError> {
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            PayloadError::new(format!("cannot create {}: {error}", parent.display()))
        })?;
    }
    let mut file = File::create(output).map_err(|error| {
        PayloadError::new(format!("cannot create {}: {error}", output.display()))
    })?;
    write_payload_at(&mut file, 0, metadata, components)
}

/// Copies `stub_exe` to `output`, appends an `RVSUITE1` payload block, and
/// returns the generated [`PayloadManifest`].
///
/// # Errors
///
/// Returns an error if `stub_exe` cannot be read, any component input cannot be
/// packed, or `output` cannot be written.
pub fn append_payload_to_stub(
    stub_exe: &Path,
    metadata: &PayloadMetadata,
    components: &[ComponentInput],
    output: &Path,
) -> Result<PayloadManifest, PayloadError> {
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            PayloadError::new(format!("cannot create {}: {error}", parent.display()))
        })?;
    }
    let mut stub_in = File::open(stub_exe).map_err(|error| {
        PayloadError::new(format!("cannot open stub {}: {error}", stub_exe.display()))
    })?;
    let mut out = File::create(output).map_err(|error| {
        PayloadError::new(format!("cannot create {}: {error}", output.display()))
    })?;
    let stub_len = io::copy(&mut stub_in, &mut out).map_err(|error| {
        PayloadError::new(format!("cannot copy stub {}: {error}", stub_exe.display()))
    })?;
    let manifest = write_payload_at(&mut out, stub_len, metadata, components)?;
    out.flush().map_err(|error| {
        PayloadError::new(format!("cannot flush {}: {error}", output.display()))
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o755);
        fs::set_permissions(output, perms).map_err(|error| {
            PayloadError::new(format!(
                "cannot mark {} executable: {error}",
                output.display()
            ))
        })?;
    }
    Ok(manifest)
}

fn write_payload_at<W: Write>(
    writer: &mut W,
    payload_offset: u64,
    metadata: &PayloadMetadata,
    components: &[ComponentInput],
) -> Result<PayloadManifest, PayloadError> {
    let mut rel_offset: u64 = 0;
    let mut entries = Vec::with_capacity(components.len());

    for input in components {
        let entry = match &input.source_dir {
            Some(dir) => write_component_tar(writer, input.id, dir, rel_offset)?,
            None => ComponentArchive {
                id: input.id,
                installed_bytes: 0,
                archive_offset: rel_offset,
                archive_len: 0,
                archive_sha256: String::new(),
                file_count: 0,
            },
        };
        rel_offset = rel_offset
            .checked_add(entry.archive_len)
            .ok_or_else(|| PayloadError::new("payload archive offset overflow"))?;
        entries.push(entry);
    }

    let manifest = PayloadManifest {
        format_version: FORMAT_VERSION,
        version: metadata.version.clone(),
        nightly: metadata.nightly,
        platform: metadata.platform,
        components: entries,
    };
    let manifest_bytes = serde_json::to_vec(&manifest)
        .map_err(|error| PayloadError::new(format!("cannot serialize manifest: {error}")))?;
    let manifest_len = u64::try_from(manifest_bytes.len())
        .map_err(|_| PayloadError::new("manifest length exceeds u64"))?;
    let payload_len = rel_offset
        .checked_add(manifest_len)
        .ok_or_else(|| PayloadError::new("payload total length overflow"))?;

    writer
        .write_all(&manifest_bytes)
        .map_err(|error| PayloadError::new(format!("cannot write manifest: {error}")))?;
    let trailer = Trailer {
        payload_offset,
        manifest_len,
        payload_len,
        manifest_sha256: sha256_bytes(&manifest_bytes),
    };
    writer
        .write_all(&trailer.encode())
        .map_err(|error| PayloadError::new(format!("cannot write trailer: {error}")))?;
    Ok(manifest)
}

struct HashingWriter<'a, W: Write> {
    inner: &'a mut W,
    hasher: Sha256,
    written: u64,
}

impl<'a, W: Write> HashingWriter<'a, W> {
    fn new(inner: &'a mut W) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
            written: 0,
        }
    }

    fn finish(self) -> (u64, [u8; 32]) {
        (self.written, self.hasher.finalize().into())
    }
}

impl<W: Write> Write for HashingWriter<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let count = self.inner.write(buf)?;
        self.hasher.update(&buf[..count]);
        self.written = self.written.saturating_add(count as u64);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

fn write_component_tar<W: Write>(
    writer: &mut W,
    id: ComponentId,
    source_dir: &Path,
    archive_offset: u64,
) -> Result<ComponentArchive, PayloadError> {
    if !source_dir.is_dir() {
        return Err(PayloadError::new(format!(
            "component {} staging directory {} does not exist",
            id.as_str(),
            source_dir.display()
        )));
    }
    let mut stats = TarStats::default();
    let hashing = HashingWriter::new(writer);
    let gz = GzEncoder::new(hashing, Compression::new(6));
    let mut builder = tar::Builder::new(gz);
    builder.follow_symlinks(false);
    append_sorted_dir(&mut builder, source_dir, Path::new(""), &mut stats)?;
    let gz = builder.into_inner().map_err(|error| {
        PayloadError::new(format!("cannot finish tar for {}: {error}", id.as_str()))
    })?;
    let hashing = gz.finish().map_err(|error| {
        PayloadError::new(format!("cannot finish gzip for {}: {error}", id.as_str()))
    })?;
    let (archive_len, digest) = hashing.finish();
    Ok(ComponentArchive {
        id,
        installed_bytes: stats.installed_bytes,
        archive_offset,
        archive_len,
        archive_sha256: hex_encode(&digest),
        file_count: stats.file_count,
    })
}

#[derive(Default)]
struct TarStats {
    installed_bytes: u64,
    file_count: u64,
}

fn append_sorted_dir<W: Write>(
    builder: &mut tar::Builder<W>,
    disk_dir: &Path,
    rel_dir: &Path,
    stats: &mut TarStats,
) -> Result<(), PayloadError> {
    let mut names = Vec::new();
    let entries = fs::read_dir(disk_dir).map_err(|error| {
        PayloadError::new(format!("cannot read {}: {error}", disk_dir.display()))
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            PayloadError::new(format!("cannot iterate {}: {error}", disk_dir.display()))
        })?;
        names.push(entry.file_name());
    }
    names.sort();

    for name in names {
        let disk_path = disk_dir.join(&name);
        let rel_path = if rel_dir.as_os_str().is_empty() {
            PathBuf::from(&name)
        } else {
            rel_dir.join(&name)
        };
        let meta = fs::symlink_metadata(&disk_path).map_err(|error| {
            PayloadError::new(format!("cannot stat {}: {error}", disk_path.display()))
        })?;
        let file_type = meta.file_type();
        if file_type.is_symlink() {
            let link_target = fs::read_link(&disk_path).map_err(|error| {
                PayloadError::new(format!(
                    "cannot read symlink {}: {error}",
                    disk_path.display()
                ))
            })?;
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(tar::EntryType::Symlink);
            header.set_size(0);
            header.set_mode(0o777);
            header.set_mtime(0);
            builder
                .append_link(&mut header, &rel_path, &link_target)
                .map_err(|error| {
                    PayloadError::new(format!(
                        "cannot pack symlink {}: {error}",
                        disk_path.display()
                    ))
                })?;
            stats.file_count = stats.file_count.saturating_add(1);
        } else if file_type.is_dir() {
            append_sorted_dir(builder, &disk_path, &rel_path, stats)?;
        } else if file_type.is_file() {
            builder
                .append_path_with_name(&disk_path, &rel_path)
                .map_err(|error| {
                    PayloadError::new(format!("cannot pack file {}: {error}", disk_path.display()))
                })?;
            stats.installed_bytes = stats.installed_bytes.saturating_add(meta.len());
            stats.file_count = stats.file_count.saturating_add(1);
        }
    }
    Ok(())
}
