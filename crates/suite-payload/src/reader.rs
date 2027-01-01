//! `RVSUITE1` payload locator, verifier, extractor, and payload-free stub copier.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};

use crate::format::{FORMAT_VERSION, TRAILER_LEN, Trailer, hex_encode};
use crate::{ComponentId, PayloadError, PayloadManifest};

/// How a payload was discovered at runtime.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PayloadSource {
    /// Separate `payload.rvsuite` file (macOS bundle Resources or sibling dev file).
    StandaloneFile(PathBuf),
    /// Appended directly to the running installer executable starting at `payload_offset`.
    AttachedExe {
        /// Path to the executable holding the appended payload.
        exe_path: PathBuf,
        /// Byte length of the executable stub before the payload begins.
        payload_offset: u64,
    },
}

/// Summary returned after extracting one component archive.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExtractedComponent {
    /// Relative paths (using `/` separators) extracted into the target root.
    pub files: Vec<String>,
    /// Total uncompressed bytes written for this component.
    pub bytes_written: u64,
}

/// Verified reader over a `RVSUITE1` offline payload.
#[derive(Debug)]
pub struct PayloadReader {
    source: PayloadSource,
    payload_offset: u64,
    manifest: PayloadManifest,
}

impl PayloadReader {
    /// Returns the verified manifest.
    #[must_use]
    pub fn manifest(&self) -> &PayloadManifest {
        &self.manifest
    }

    /// Returns where the payload was opened from.
    #[must_use]
    pub fn source(&self) -> &PayloadSource {
        &self.source
    }

    /// Verifies and extracts a single component archive into `target_dir`,
    /// invoking `on_bytes` as uncompressed bytes are written.
    ///
    /// # Errors
    ///
    /// Returns an error if the component is absent, its SHA-256 checksum fails,
    /// an archive path attempts directory traversal, or any file write fails.
    pub fn extract_component_to<F>(
        &self,
        id: ComponentId,
        target_dir: &Path,
        mut on_bytes: F,
    ) -> Result<ExtractedComponent, PayloadError>
    where
        F: FnMut(u64),
    {
        let entry = self.manifest.component(id).ok_or_else(|| {
            PayloadError::new(format!(
                "component {} is not present in this payload",
                id.as_str()
            ))
        })?;
        if entry.archive_len == 0 {
            return Ok(ExtractedComponent {
                files: Vec::new(),
                bytes_written: 0,
            });
        }

        let path = self.backing_path();
        let abs_offset = self
            .payload_offset
            .checked_add(entry.archive_offset)
            .ok_or_else(|| PayloadError::new("component archive offset overflow"))?;
        verify_slice_sha256(path, abs_offset, entry.archive_len, &entry.archive_sha256)?;

        let mut file = File::open(path).map_err(|error| {
            PayloadError::new(format!("cannot open {}: {error}", path.display()))
        })?;
        file.seek(SeekFrom::Start(abs_offset)).map_err(|error| {
            PayloadError::new(format!("cannot seek {}: {error}", path.display()))
        })?;
        let limited = file.take(entry.archive_len);
        let decoder = GzDecoder::new(limited);
        let mut archive = tar::Archive::new(decoder);

        let mut extracted_files = Vec::new();
        let mut bytes_written: u64 = 0;

        let tar_entries = archive.entries().map_err(|error| {
            PayloadError::new(format!("cannot read tar for {}: {error}", id.as_str()))
        })?;
        for raw in tar_entries {
            let mut tar_entry = raw.map_err(|error| {
                PayloadError::new(format!("corrupt tar entry in {}: {error}", id.as_str()))
            })?;
            let rel_path = sanitize_relative_path(&tar_entry.path().map_err(|error| {
                PayloadError::new(format!("invalid tar path in {}: {error}", id.as_str()))
            })?)?;
            let dst = target_dir.join(&rel_path);
            let entry_type = tar_entry.header().entry_type();
            if entry_type.is_dir() {
                fs::create_dir_all(&dst).map_err(|error| {
                    PayloadError::new(format!("cannot create dir {}: {error}", dst.display()))
                })?;
                continue;
            }
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).map_err(|error| {
                    PayloadError::new(format!("cannot create dir {}: {error}", parent.display()))
                })?;
            }
            if entry_type.is_symlink() {
                let target = tar_entry
                    .link_name()
                    .map_err(|error| {
                        PayloadError::new(format!("cannot read symlink target: {error}"))
                    })?
                    .ok_or_else(|| PayloadError::new("symlink entry has no target"))?
                    .into_owned();
                create_symlink(&target, &dst)?;
                extracted_files.push(slash_string(&rel_path));
            } else if entry_type.is_file() {
                let written = write_regular_entry(&mut tar_entry, &dst, &mut on_bytes)?;
                bytes_written = bytes_written.saturating_add(written);
                extracted_files.push(slash_string(&rel_path));
            }
        }

        Ok(ExtractedComponent {
            files: extracted_files,
            bytes_written,
        })
    }

    fn backing_path(&self) -> &Path {
        match &self.source {
            PayloadSource::StandaloneFile(path) => path,
            PayloadSource::AttachedExe { exe_path, .. } => exe_path,
        }
    }
}

/// Opens a standalone `payload.rvsuite` file or an installer binary with an
/// appended `RVSUITE1` trailer.
///
/// # Errors
///
/// Returns an error if the file cannot be read, lacks a valid trailer, fails
/// manifest SHA-256 verification, or uses an unsupported format version.
pub fn open_file(path: &Path) -> Result<PayloadReader, PayloadError> {
    let (source, payload_offset, manifest) = open_internal(path, false)?;
    Ok(PayloadReader {
        source,
        payload_offset,
        manifest,
    })
}

/// Discovers and opens the embedded payload for an installer executable.
///
/// Lookup order:
/// 1. macOS bundle `Contents/Resources/payload.rvsuite`
/// 2. Appended `RVSUITE1` trailer inside `exe_path`
/// 3. Sibling `payload.rvsuite` next to `exe_path` (local development fallback)
///
/// # Errors
///
/// Returns an error if no valid payload is found in any of the three locations.
pub fn open_embedded(exe_path: &Path) -> Result<PayloadReader, PayloadError> {
    if let Some(app_root) = find_enclosing_macos_app(exe_path) {
        let resource = app_root
            .join("Contents")
            .join("Resources")
            .join("payload.rvsuite");
        if resource.is_file() {
            return open_file(&resource);
        }
    }
    match open_internal(exe_path, true) {
        Ok((source, payload_offset, manifest)) => Ok(PayloadReader {
            source,
            payload_offset,
            manifest,
        }),
        Err(attached_err) => {
            if let Some(parent) = exe_path.parent() {
                let sibling = parent.join("payload.rvsuite");
                if sibling.is_file() {
                    return open_file(&sibling);
                }
            }
            Err(attached_err)
        }
    }
}

/// If `exe_path` sits at `<App>.app/Contents/MacOS/<bin>`, returns `<App>.app`.
#[must_use]
pub fn find_enclosing_macos_app(exe_path: &Path) -> Option<PathBuf> {
    let macos_dir = exe_path.parent()?;
    if macos_dir.file_name()?.to_str()? != "MacOS" {
        return None;
    }
    let contents_dir = macos_dir.parent()?;
    if contents_dir.file_name()?.to_str()? != "Contents" {
        return None;
    }
    let app_dir = contents_dir.parent()?;
    if app_dir.extension()?.to_str()? == "app" {
        Some(app_dir.to_path_buf())
    } else {
        None
    }
}

/// Copies the installer executable to `dst` without any appended payload bytes.
///
/// On Windows and Linux this strips bytes at and after `payload_offset` when
/// `source` is [`PayloadSource::AttachedExe`], and also detects any appended
/// `RVSUITE1` trailer on `exe_path` even when `source` is a standalone file.
///
/// # Errors
///
/// Returns an error if `exe_path` cannot be read or `dst` cannot be written.
pub fn copy_stub_without_payload(
    exe_path: &Path,
    source: &PayloadSource,
    dst: &Path,
) -> Result<(), PayloadError> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            PayloadError::new(format!("cannot create {}: {error}", parent.display()))
        })?;
    }
    let strip_offset = match source {
        PayloadSource::AttachedExe { payload_offset, .. } => Some(*payload_offset),
        PayloadSource::StandaloneFile(_) => detect_attached_payload_offset(exe_path),
    };
    let mut input = File::open(exe_path).map_err(|error| {
        PayloadError::new(format!("cannot open {}: {error}", exe_path.display()))
    })?;
    let mut out = File::create(dst)
        .map_err(|error| PayloadError::new(format!("cannot create {}: {error}", dst.display())))?;

    if let Some(payload_offset) = strip_offset {
        let mut limited = input.take(payload_offset);
        let copied = io::copy(&mut limited, &mut out).map_err(|error| {
            PayloadError::new(format!("cannot copy stub to {}: {error}", dst.display()))
        })?;
        if copied != payload_offset {
            return Err(PayloadError::new(format!(
                "short stub copy: expected {payload_offset} bytes, copied {copied}"
            )));
        }
    } else {
        io::copy(&mut input, &mut out).map_err(|error| {
            PayloadError::new(format!("cannot copy stub to {}: {error}", dst.display()))
        })?;
    }
    out.flush()
        .map_err(|error| PayloadError::new(format!("cannot flush {}: {error}", dst.display())))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dst, fs::Permissions::from_mode(0o755)).map_err(|error| {
            PayloadError::new(format!("cannot chmod {}: {error}", dst.display()))
        })?;
    }
    Ok(())
}

fn detect_attached_payload_offset(exe_path: &Path) -> Option<u64> {
    let (_, payload_offset, _) = open_internal(exe_path, true).ok()?;
    (payload_offset > 0).then_some(payload_offset)
}

fn open_internal(
    path: &Path,
    treat_as_exe: bool,
) -> Result<(PayloadSource, u64, PayloadManifest), PayloadError> {
    let mut file = File::open(path)
        .map_err(|error| PayloadError::new(format!("cannot open {}: {error}", path.display())))?;
    let file_len = file
        .metadata()
        .map_err(|error| PayloadError::new(format!("cannot stat {}: {error}", path.display())))?
        .len();
    if file_len < TRAILER_LEN {
        return Err(PayloadError::new(format!(
            "{} is too small ({file_len} bytes) to contain an RVSUITE1 payload",
            path.display()
        )));
    }
    file.seek(SeekFrom::End(-(i64::try_from(TRAILER_LEN).unwrap_or(64))))
        .map_err(|error| PayloadError::new(format!("cannot seek {}: {error}", path.display())))?;
    let mut trailer_buf = [0_u8; 64];
    file.read_exact(&mut trailer_buf)
        .map_err(|error| PayloadError::new(format!("cannot read trailer: {error}")))?;
    let trailer = Trailer::decode(&trailer_buf, file_len)?;

    let manifest_offset = trailer
        .payload_offset
        .checked_add(trailer.payload_len)
        .and_then(|end| end.checked_sub(trailer.manifest_len))
        .ok_or_else(|| PayloadError::new("manifest offset calculation overflow"))?;
    file.seek(SeekFrom::Start(manifest_offset))
        .map_err(|error| PayloadError::new(format!("cannot seek manifest: {error}")))?;
    let manifest_len_usize = usize::try_from(trailer.manifest_len)
        .map_err(|_| PayloadError::new("manifest exceeds platform usize"))?;
    let mut manifest_bytes = vec![0_u8; manifest_len_usize];
    file.read_exact(&mut manifest_bytes)
        .map_err(|error| PayloadError::new(format!("cannot read manifest: {error}")))?;

    let actual_hash = crate::format::sha256_bytes(&manifest_bytes);
    if actual_hash != trailer.manifest_sha256 {
        return Err(PayloadError::new(
            "payload manifest SHA-256 verification failed",
        ));
    }
    let manifest: PayloadManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|error| PayloadError::new(format!("invalid payload manifest JSON: {error}")))?;
    if manifest.format_version != FORMAT_VERSION {
        return Err(PayloadError::new(format!(
            "unsupported payload format version {} (expected {FORMAT_VERSION})",
            manifest.format_version
        )));
    }

    let source = if treat_as_exe && trailer.payload_offset > 0 {
        PayloadSource::AttachedExe {
            exe_path: path.to_path_buf(),
            payload_offset: trailer.payload_offset,
        }
    } else {
        PayloadSource::StandaloneFile(path.to_path_buf())
    };
    Ok((source, trailer.payload_offset, manifest))
}

fn verify_slice_sha256(
    path: &Path,
    offset: u64,
    len: u64,
    expected_hex: &str,
) -> Result<(), PayloadError> {
    let mut file = File::open(path)
        .map_err(|error| PayloadError::new(format!("cannot open {}: {error}", path.display())))?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|error| PayloadError::new(format!("cannot seek {}: {error}", path.display())))?;
    let mut limited = file.take(len);
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let count = limited
            .read(&mut buf)
            .map_err(|error| PayloadError::new(format!("cannot read payload slice: {error}")))?;
        if count == 0 {
            break;
        }
        hasher.update(&buf[..count]);
        total = total.saturating_add(count as u64);
    }
    if total != len {
        return Err(PayloadError::new(format!(
            "truncated payload slice: expected {len} bytes, read {total}"
        )));
    }
    let actual_hex = hex_encode(&hasher.finalize());
    if actual_hex != expected_hex {
        return Err(PayloadError::new(format!(
            "component archive SHA-256 mismatch: expected {expected_hex}, got {actual_hex}"
        )));
    }
    Ok(())
}

fn sanitize_relative_path(path: &Path) -> Result<PathBuf, PayloadError> {
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(PayloadError::new(format!(
                    "unsafe archive path rejected: {}",
                    path.display()
                )));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(PayloadError::new("empty archive path rejected"));
    }
    Ok(clean)
}

fn slash_string(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn write_regular_entry<R: Read, F: FnMut(u64)>(
    entry: &mut tar::Entry<'_, R>,
    dst: &Path,
    on_bytes: &mut F,
) -> Result<u64, PayloadError> {
    if dst.exists() || fs::symlink_metadata(dst).is_ok() {
        let _ = fs::remove_file(dst);
    }
    let mut out = File::create(dst)
        .map_err(|error| PayloadError::new(format!("cannot create {}: {error}", dst.display())))?;
    let mut buf = vec![0_u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let count = entry
            .read(&mut buf)
            .map_err(|error| PayloadError::new(format!("cannot read tar stream: {error}")))?;
        if count == 0 {
            break;
        }
        out.write_all(&buf[..count]).map_err(|error| {
            PayloadError::new(format!("cannot write {}: {error}", dst.display()))
        })?;
        total = total.saturating_add(count as u64);
        on_bytes(count as u64);
    }
    out.flush()
        .map_err(|error| PayloadError::new(format!("cannot flush {}: {error}", dst.display())))?;
    #[cfg(unix)]
    if let Ok(mode) = entry.header().mode() {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dst, fs::Permissions::from_mode(mode));
    }
    Ok(total)
}

#[cfg(unix)]
fn create_symlink(target: &Path, dst: &Path) -> Result<(), PayloadError> {
    if fs::symlink_metadata(dst).is_ok() {
        let _ = fs::remove_file(dst);
    }
    std::os::unix::fs::symlink(target, dst).map_err(|error| {
        PayloadError::new(format!(
            "cannot create symlink {} -> {}: {error}",
            dst.display(),
            target.display()
        ))
    })
}

#[cfg(windows)]
fn create_symlink(target: &Path, dst: &Path) -> Result<(), PayloadError> {
    if fs::symlink_metadata(dst).is_ok() {
        let _ = fs::remove_file(dst);
    }
    std::os::windows::fs::symlink_file(target, dst).map_err(|error| {
        PayloadError::new(format!(
            "cannot create symlink {} -> {}: {error}",
            dst.display(),
            target.display()
        ))
    })
}
