use std::fs;
use std::io::Write as _;

use tempfile::TempDir;

use crate::{
    ComponentId, ComponentInput, PayloadMetadata, PayloadSource, TargetPlatform,
    append_payload_to_stub, copy_stub_without_payload, find_enclosing_macos_app, open_embedded,
    open_file, write_payload_file,
};

fn sample_metadata() -> PayloadMetadata {
    PayloadMetadata {
        version: "0.3.1".to_owned(),
        nightly: false,
        platform: TargetPlatform::Windows,
    }
}

#[test]
fn round_trip_selective_extraction_and_progress() {
    let dir = TempDir::new().expect("tempdir");
    let agent_src = dir.path().join("src-agent");
    let workshop_src = dir.path().join("src-workshop");
    fs::create_dir_all(agent_src.join("bin")).expect("mkdir agent");
    fs::create_dir_all(workshop_src.join("bin")).expect("mkdir workshop");
    fs::write(
        agent_src.join("bin").join("runvil.exe"),
        b"agent-binary-bytes",
    )
    .expect("write");
    fs::write(
        workshop_src.join("bin").join("rv-workshop.exe"),
        b"workshop-binary-content-123456",
    )
    .expect("write");

    let payload_path = dir.path().join("payload.rvsuite");
    let manifest = write_payload_file(
        &sample_metadata(),
        &[
            ComponentInput {
                id: ComponentId::Agent,
                source_dir: Some(agent_src),
            },
            ComponentInput {
                id: ComponentId::AgentService,
                source_dir: None,
            },
            ComponentInput {
                id: ComponentId::Workshop,
                source_dir: Some(workshop_src),
            },
        ],
        &payload_path,
    )
    .expect("pack payload");

    assert_eq!(manifest.components.len(), 3);
    assert_eq!(
        manifest
            .component(ComponentId::AgentService)
            .expect("svc")
            .archive_len,
        0
    );

    let reader = open_file(&payload_path).expect("open payload");
    assert_eq!(reader.manifest(), &manifest);

    // Extract only Agent, skipping Workshop completely.
    let target = dir.path().join("install");
    let mut progress_bytes = 0_u64;
    let extracted = reader
        .extract_component_to(ComponentId::Agent, &target, |delta| {
            progress_bytes += delta;
        })
        .expect("extract agent");

    assert_eq!(extracted.files, vec!["bin/runvil.exe"]);
    assert_eq!(progress_bytes, 18);
    assert_eq!(
        fs::read(target.join("bin").join("runvil.exe")).expect("read extracted"),
        b"agent-binary-bytes"
    );
    assert!(!target.join("bin").join("rv-workshop.exe").exists());
}

#[test]
fn appended_stub_opens_and_strips_cleanly_for_uninstaller() {
    let dir = TempDir::new().expect("tempdir");
    let stub = dir.path().join("stub.exe");
    let stub_bytes = b"MZ-fake-stub-header-0123456789abcdef";
    fs::write(&stub, stub_bytes).expect("write stub");

    let agent_src = dir.path().join("src-agent");
    fs::create_dir_all(agent_src.join("bin")).expect("mkdir");
    fs::write(agent_src.join("bin").join("runvil.exe"), b"payload-data").expect("write");

    let setup_exe = dir.path().join("Runvil-Suite_x64-setup.exe");
    append_payload_to_stub(
        &stub,
        &sample_metadata(),
        &[ComponentInput {
            id: ComponentId::Agent,
            source_dir: Some(agent_src),
        }],
        &setup_exe,
    )
    .expect("append payload");

    let reader = open_embedded(&setup_exe).expect("open embedded");
    assert_eq!(
        reader.source(),
        &PayloadSource::AttachedExe {
            exe_path: setup_exe.clone(),
            payload_offset: stub_bytes.len() as u64,
        }
    );

    let stripped = dir.path().join("uninstall.exe");
    copy_stub_without_payload(&setup_exe, reader.source(), &stripped).expect("copy stub");
    assert_eq!(fs::read(&stripped).expect("read stripped"), stub_bytes);

    // Even if a sibling `payload.rvsuite` sits beside `setup_exe`, `open_embedded`
    // prefers the executable's own attached payload, and `copy_stub_without_payload`
    // still strips any appended payload even when given a StandaloneFile source.
    let sibling = dir.path().join("payload.rvsuite");
    let other_src = dir.path().join("src-other");
    fs::create_dir_all(other_src.join("bin")).expect("mkdir other");
    fs::write(other_src.join("bin").join("runvil.exe"), b"sibling-data").expect("write");
    let mut other_meta = sample_metadata();
    other_meta.version = "9.9.9".to_owned();
    write_payload_file(
        &other_meta,
        &[ComponentInput {
            id: ComponentId::Agent,
            source_dir: Some(other_src),
        }],
        &sibling,
    )
    .expect("pack sibling");

    let preferred = open_embedded(&setup_exe).expect("open preferred");
    assert_eq!(preferred.manifest().version, "0.3.1");
    assert!(matches!(
        preferred.source(),
        PayloadSource::AttachedExe { .. }
    ));

    let stripped_from_standalone = dir.path().join("uninstall-standalone.exe");
    copy_stub_without_payload(
        &setup_exe,
        &PayloadSource::StandaloneFile(sibling),
        &stripped_from_standalone,
    )
    .expect("strip even with standalone source");
    assert_eq!(
        fs::read(&stripped_from_standalone).expect("read stripped standalone"),
        stub_bytes
    );
}

#[test]
fn rejects_corrupted_component_slice() {
    let dir = TempDir::new().expect("tempdir");
    let agent_src = dir.path().join("src-agent");
    fs::create_dir_all(&agent_src).expect("mkdir");
    fs::write(agent_src.join("runvil.exe"), b"original-clean-bytes").expect("write");

    let payload_path = dir.path().join("payload.rvsuite");
    write_payload_file(
        &sample_metadata(),
        &[ComponentInput {
            id: ComponentId::Agent,
            source_dir: Some(agent_src),
        }],
        &payload_path,
    )
    .expect("pack");

    // Flip a byte inside the first component's compressed archive.
    let mut raw = fs::read(&payload_path).expect("read");
    raw[2] ^= 0xff;
    let mut f = fs::File::create(&payload_path).expect("recreate");
    f.write_all(&raw).expect("write");

    let reader = open_file(&payload_path).expect("manifest still intact");
    let err = reader
        .extract_component_to(ComponentId::Agent, &dir.path().join("out"), |_| {})
        .expect_err("corrupt component must fail sha256");
    assert!(err.to_string().contains("SHA-256 mismatch"), "{err}");
}

#[test]
fn rejects_missing_trailer() {
    let dir = TempDir::new().expect("tempdir");
    let plain = dir.path().join("plain.bin");
    fs::write(
        &plain,
        b"not an rvsuite payload at all, even when longer than sixty four bytes 1234567890",
    )
    .expect("write");
    let err = open_file(&plain).expect_err("must reject non-payload");
    assert!(err.to_string().contains("RVSUITE1"), "{err}");
}

#[test]
fn detects_macos_app_bundle_ancestry() {
    let exe = std::path::Path::new(
        "/Volumes/Runvil/Runvil Suite Installer.app/Contents/MacOS/Runvil Suite Installer",
    );
    assert_eq!(
        find_enclosing_macos_app(exe),
        Some(std::path::PathBuf::from(
            "/Volumes/Runvil/Runvil Suite Installer.app"
        ))
    );
    assert_eq!(
        find_enclosing_macos_app(std::path::Path::new("/usr/local/bin/runvil")),
        None
    );
}
