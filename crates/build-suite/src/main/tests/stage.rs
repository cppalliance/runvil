//! Unit tests for `build-suite` staging and `RVSUITE1` offline installer packing.

use std::path::PathBuf;

use suite_payload::{ComponentId, open_embedded, open_file};
use tempfile::TempDir;

use super::{FakeRunner, act, success, write_file};
use crate::SuiteEnvironment;
use crate::args::{Platform, SuiteRequest};
use crate::stage::build_suite;

#[test]
fn packs_windows_self_extracting_installer_with_all_components() {
    let dir = TempDir::new().expect("tempdir");
    let assets = dir.path().join("assets");
    let icons = dir.path().join("icons");
    let out = dir.path().join("out");
    let stub = dir.path().join("runvil-suite-installer.exe");
    write_file(&stub, b"MZ-stub-exe-bytes-0123456789");
    write_file(&icons.join("icon.png"), b"png");
    write_file(
        &assets.join("runvil-x86_64-pc-windows-msvc.zip"),
        b"fake-zip",
    );
    write_file(&assets.join("rv-assistant.exe"), b"assistant-bin");
    write_file(&assets.join("rv-workshop.exe"), b"workshop-bin");
    write_file(&assets.join("teachpad.exe"), b"teachpad-bin");

    let mut runner = FakeRunner::with_responses(vec![act(
        |cmd| {
            assert_eq!(cmd.program, PathBuf::from("tar"));
            let dest = PathBuf::from(&cmd.args[3]);
            write_file(&dest.join("runvil.exe"), b"runvil-agent-bin");
            write_file(&dest.join("terminal-sandbox.exe"), b"sandbox-bin");
        },
        success(""),
    )]);

    let request = SuiteRequest {
        platform: Platform::Windows,
        version: "0.3.1".to_owned(),
        nightly: false,
        assets,
        icons_dir: icons,
        stub,
        output_dir: out.clone(),
    };
    let env = SuiteEnvironment {
        cwd: dir.path().to_path_buf(),
    };
    let built = build_suite(&request, &env, &mut runner).expect("build windows suite");
    assert_eq!(built, out.join("Runvil-Suite_x64-setup.exe"));

    let reader = open_embedded(&built).expect("open packed setup exe");
    let ids: Vec<ComponentId> = reader
        .manifest()
        .components
        .iter()
        .map(|entry| entry.id)
        .collect();
    assert_eq!(
        ids,
        vec![
            ComponentId::Agent,
            ComponentId::AgentService,
            ComponentId::Assistant,
            ComponentId::Workshop,
            ComponentId::TeachPad,
        ]
    );
}

#[test]
fn packs_linux_arm_without_optional_teachpad() {
    let dir = TempDir::new().expect("tempdir");
    let assets = dir.path().join("assets");
    let icons = dir.path().join("icons");
    let out = dir.path().join("out");
    let stub = dir.path().join("runvil-suite-installer");
    write_file(&stub, b"\x7fELF-stub");
    write_file(&icons.join("icon.png"), b"png");
    write_file(&icons.join("runvil-assistant.png"), b"as-png");
    write_file(&icons.join("runvil-workshop.png"), b"ws-png");
    write_file(
        &assets.join("runvil-aarch64-unknown-linux-gnu.tar.gz"),
        b"fake-tar",
    );
    write_file(&assets.join("Runvil-Assistant.AppImage"), b"assistant-img");
    write_file(&assets.join("Runvil-Workshop.AppImage"), b"workshop-img");

    let mut runner = FakeRunner::with_responses(vec![act(
        |cmd| {
            let dest = PathBuf::from(&cmd.args[3]);
            write_file(&dest.join("runvil"), b"runvil-arm64");
        },
        success(""),
    )]);

    let request = SuiteRequest {
        platform: Platform::LinuxArm,
        version: "0.3.1".to_owned(),
        nightly: true,
        assets,
        icons_dir: icons,
        stub,
        output_dir: out.clone(),
    };
    let env = SuiteEnvironment {
        cwd: dir.path().to_path_buf(),
    };
    let built = build_suite(&request, &env, &mut runner).expect("build linux arm suite");
    assert_eq!(built, out.join("Runvil-Suite-Nightly_aarch64-setup.run"));

    let reader = open_embedded(&built).expect("open packed .run");
    assert!(reader.manifest().nightly);
    assert!(reader.manifest().component(ComponentId::TeachPad).is_none());
}

#[test]
fn packs_macos_bundle_with_resources_payload_and_wraps_dmg() {
    let dir = TempDir::new().expect("tempdir");
    let assets = dir.path().join("assets");
    let icons = dir.path().join("icons");
    let out = dir.path().join("out");
    let stub = dir.path().join("runvil-suite-installer");
    write_file(&stub, b"mach-o-stub");
    write_file(&icons.join("icon.icns"), b"icns");
    write_file(&assets.join("runvil-aarch64-apple-darwin.tar.gz"), b"tar");
    write_file(
        &assets.join("Runvil Assistant.app/Contents/MacOS/rv-assistant"),
        b"as",
    );
    write_file(
        &assets.join("Runvil Workshop.app/Contents/MacOS/rv-workshop"),
        b"ws",
    );
    write_file(&assets.join("TeachPad.app/Contents/MacOS/teachpad"), b"tp");

    let mut runner = FakeRunner::with_responses(vec![
        act(
            |cmd| {
                let dest = PathBuf::from(&cmd.args[3]);
                write_file(&dest.join("runvil"), b"runvil-mac");
            },
            success(""),
        ),
        act(
            |cmd| {
                let dst = PathBuf::from(&cmd.args[1]);
                write_file(&dst.join("Contents/MacOS/rv-assistant"), b"as");
            },
            success(""),
        ),
        act(
            |cmd| {
                let dst = PathBuf::from(&cmd.args[1]);
                write_file(&dst.join("Contents/MacOS/rv-workshop"), b"ws");
            },
            success(""),
        ),
        act(
            |cmd| {
                let dst = PathBuf::from(&cmd.args[1]);
                write_file(&dst.join("Contents/MacOS/teachpad"), b"tp");
            },
            success(""),
        ),
        act(
            |cmd| {
                assert_eq!(cmd.program, PathBuf::from("codesign"));
                let app_dir = PathBuf::from(&cmd.args[3]);
                let payload = app_dir.join("Contents/Resources/payload.rvsuite");
                assert!(payload.is_file());
                let reader = open_file(&payload).expect("valid macOS Resources payload");
                assert_eq!(reader.manifest().components.len(), 5);
                assert!(app_dir.join("Contents/Info.plist").is_file());
            },
            success(""),
        ),
        act(
            |cmd| {
                assert_eq!(cmd.program, PathBuf::from("hdiutil"));
                let dmg_out = PathBuf::from(cmd.args.last().expect("dmg output"));
                write_file(&dmg_out, b"fake-dmg");
            },
            success(""),
        ),
    ]);

    let request = SuiteRequest {
        platform: Platform::MacOsArm,
        version: "0.3.1".to_owned(),
        nightly: false,
        assets,
        icons_dir: icons,
        stub,
        output_dir: out.clone(),
    };
    let env = SuiteEnvironment {
        cwd: dir.path().to_path_buf(),
    };
    let built = build_suite(&request, &env, &mut runner).expect("build macos dmg");
    assert_eq!(built, out.join("Runvil-Suite_aarch64-setup.dmg"));
}
