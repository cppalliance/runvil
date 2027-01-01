//! Unit tests for full Runvil Suite staging and Qt IFW build pipelines.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{
    FakeResponse, FakeRunner, act, failure, fake_ifw, ifw_version_ok, repository_root, success,
    write_file,
};
use crate::args::{Platform, SuiteRequest};
use crate::stage::build_suite;
use crate::{CommandSpec, SuiteEnvironment};

struct Fixture {
    _temp: TempDir,
    assets: PathBuf,
    icons: PathBuf,
    output: PathBuf,
    qtifw: PathBuf,
    env: SuiteEnvironment,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().expect("tempdir");
        let assets = temp.path().join("assets");
        let icons = temp.path().join("icons");
        let output = temp.path().join("out");
        std::fs::create_dir_all(&assets).expect("assets dir");
        for icon in ["icon.png", "icon.ico", "icon.icns"] {
            write_file(&icons.join(icon), icon.as_bytes());
        }
        let qtifw = fake_ifw(temp.path());
        let env = SuiteEnvironment {
            workspace_root: repository_root(),
            cwd: temp.path().to_path_buf(),
            qtifw_dir: Some(qtifw.clone().into_os_string()),
            path: None,
            release_date: "2026-12-31".to_owned(),
        };
        Self {
            _temp: temp,
            assets,
            icons,
            output,
            qtifw,
            env,
        }
    }

    fn request(&self, platform: Platform, nightly: bool) -> SuiteRequest {
        SuiteRequest {
            platform,
            version: "0.3.1".to_owned(),
            nightly,
            assets: self.assets.clone(),
            icons_dir: self.icons.clone(),
            output_dir: self.output.clone(),
            qtifw_dir: Some(self.qtifw.clone()),
        }
    }
}

fn populate_windows_assets(assets: &Path, include_teachpad: bool) {
    write_file(&assets.join("runvil-x86_64-pc-windows-msvc.zip"), b"zip");
    write_file(&assets.join("rv-workshop.exe"), b"workshop");
    write_file(&assets.join("rv-assistant.exe"), b"assistant");
    if include_teachpad {
        write_file(&assets.join("teachpad.exe"), b"teachpad");
    }
}

fn populate_macos_assets(assets: &Path, arch_archive: &str, include_teachpad: bool) {
    write_file(&assets.join(arch_archive), b"targz");
    write_file(
        &assets
            .join("Runvil Workshop.app")
            .join("Contents")
            .join("MacOS")
            .join("rv-workshop"),
        b"ws",
    );
    write_file(
        &assets
            .join("Runvil Assistant.app")
            .join("Contents")
            .join("MacOS")
            .join("rv-assistant"),
        b"asst",
    );
    if include_teachpad {
        write_file(
            &assets
                .join("TeachPad.app")
                .join("Contents")
                .join("MacOS")
                .join("teachpad"),
            b"tp",
        );
    }
}

fn populate_linux_assets(assets: &Path, arch_archive: &str, include_teachpad: bool) {
    write_file(&assets.join(arch_archive), b"targz");
    write_file(&assets.join("Runvil-Workshop.AppImage"), b"ws-appimage");
    write_file(&assets.join("Runvil-Assistant.AppImage"), b"asst-appimage");
    if include_teachpad {
        write_file(&assets.join("TeachPad.AppImage"), b"tp-appimage");
    }
}

fn arg_after(command: &CommandSpec, flag: &str) -> PathBuf {
    let idx = command
        .args
        .iter()
        .position(|arg| arg == OsStr::new(flag))
        .unwrap_or_else(|| panic!("missing {flag} in {command:?}"));
    PathBuf::from(&command.args[idx + 1])
}

fn fake_tar_extract_agent(bin_name: &'static str) -> FakeResponse {
    act(
        move |command| {
            let dest = arg_after(command, "-C");
            write_file(&dest.join(bin_name), b"runvil-bin");
            write_file(&dest.join("terminal-sandbox"), b"sandbox-bin");
            write_file(&dest.join("runvil-runtime").join("helper"), b"runtime");
        },
        success(""),
    )
}

fn fake_ditto_copy() -> FakeResponse {
    act(
        |command| {
            let dst = PathBuf::from(command.args.last().expect("ditto destination"));
            write_file(&dst.join("Contents").join("Info.plist"), b"plist");
        },
        success(""),
    )
}

fn assert_agent_service_package(packages: &Path) {
    let service_xml =
        std::fs::read_to_string(packages.join("com.runvil.agent.service/meta/package.xml"))
            .expect("agent service package.xml");
    assert!(
        service_xml.contains("<DisplayName>Runvil Background Service</DisplayName>"),
        "{service_xml}"
    );
    assert!(
        service_xml.contains(
            "<Description>Start the local Runvil daemon automatically at login.</Description>"
        ),
        "{service_xml}"
    );
    assert!(
        service_xml.contains("<SortingPriority>450</SortingPriority>"),
        "{service_xml}"
    );
    assert!(
        service_xml.contains("<Dependencies>com.runvil.agent</Dependencies>"),
        "{service_xml}"
    );
    assert!(
        service_xml.contains("<Default>true</Default>"),
        "{service_xml}"
    );
    assert!(
        service_xml.contains("<Script>installscript.qs</Script>"),
        "{service_xml}"
    );
    let service_script =
        std::fs::read_to_string(packages.join("com.runvil.agent.service/meta/installscript.qs"))
            .expect("agent service installscript.qs");
    assert!(
        service_script.contains("RUNVIL_SKIP_SERVICE_INSTALL"),
        "{service_script}"
    );
    assert!(
        service_script.contains("runvilIsUpgrade"),
        "{service_script}"
    );
    assert!(
        service_script.contains("UNDOEXECUTE") && service_script.contains("uninstall"),
        "{service_script}"
    );
}

#[test]
fn windows_build_stages_five_packages_no_speech_and_runs_binarycreator() {
    let fixture = Fixture::new();
    populate_windows_assets(&fixture.assets, true);
    let expected_out = fixture.output.join("Runvil-Suite_x64-setup.exe");

    let binarycreator_step = act(
        |command| {
            let packages = arg_after(command, "-p");
            let config = arg_after(command, "-c");
            assert!(config.is_file(), "config.xml missing");
            let cfg_dir = config.parent().expect("config dir");
            for file in [
                "installer-logo.png",
                "installer-logo@2x.png",
                "installer-watermark.png",
                "installer-watermark@2x.png",
                "icon.png",
                "icon.ico",
                "controller.qs",
            ] {
                assert!(cfg_dir.join(file).is_file(), "missing config/{file}");
            }
            assert!(
                packages
                    .join("com.runvil.agent/data/bin/runvil.exe")
                    .is_file()
            );
            assert!(
                packages
                    .join("com.runvil.agent/data/bin/runvil-runtime/helper")
                    .is_file()
            );
            assert!(
                packages
                    .join("com.runvil.workshop/data/bin/rv-workshop.exe")
                    .is_file()
            );
            assert!(
                packages
                    .join("com.runvil.assistant/data/bin/rv-assistant.exe")
                    .is_file()
            );
            assert!(
                packages
                    .join("com.runvil.teachpad/data/bin/teachpad.exe")
                    .is_file()
            );
            let teachpad_xml =
                std::fs::read_to_string(packages.join("com.runvil.teachpad/meta/package.xml"))
                    .expect("teachpad package.xml");
            assert!(
                teachpad_xml.contains("<Dependencies>com.runvil.agent</Dependencies>"),
                "{teachpad_xml}"
            );
            assert_agent_service_package(&packages);
            assert!(!packages.join("com.runvil.speech").exists());
            assert!(!packages.join("com.runvil.speech.cuda").exists());
            let out = PathBuf::from(command.args.last().expect("output path"));
            write_file(&out, b"exe");
        },
        success(""),
    );

    let mut runner = FakeRunner::with_responses(vec![
        ifw_version_ok(),
        fake_tar_extract_agent("runvil.exe"),
        binarycreator_step,
    ]);
    let built = build_suite(
        &fixture.request(Platform::Windows, false),
        &fixture.env,
        &mut runner,
    )
    .expect("windows build");

    assert_eq!(built, expected_out);
    assert!(built.is_file());
    assert_eq!(runner.commands.len(), 3);
    assert_eq!(runner.commands[1].program, PathBuf::from("tar"));
    assert_eq!(runner.commands[1].args[0], OsStr::new("-xf"));
}

#[test]
fn macos_build_runs_binarycreator_codesign_and_hdiutil_in_sequence() {
    let fixture = Fixture::new();
    populate_macos_assets(&fixture.assets, "runvil-aarch64-apple-darwin.tar.gz", true);
    let expected_dmg = fixture
        .output
        .join("Runvil-Suite-Nightly_aarch64-setup.dmg");

    let binarycreator_step = act(
        |command| {
            let packages = arg_after(command, "-p");
            assert!(packages.join("com.runvil.agent/data/bin/runvil").is_file());
            assert_agent_service_package(&packages);
            assert!(
                packages
                    .join("com.runvil.workshop/data/Runvil Workshop.app")
                    .is_dir()
            );
            assert!(
                packages
                    .join("com.runvil.assistant/data/Runvil Assistant.app")
                    .is_dir()
            );
            assert!(
                packages
                    .join("com.runvil.teachpad/data/TeachPad.app")
                    .is_dir()
            );
            let app = PathBuf::from(command.args.last().expect("installer app path"));
            write_file(&app.join("Contents").join("Info.plist"), b"ifw-app");
        },
        success(""),
    );
    let hdiutil_step = act(
        |command| {
            let dmg = PathBuf::from(command.args.last().expect("dmg path"));
            write_file(&dmg, b"dmg-bytes");
        },
        success(""),
    );

    let mut runner = FakeRunner::with_responses(vec![
        ifw_version_ok(),
        fake_tar_extract_agent("runvil"),
        fake_ditto_copy(),
        fake_ditto_copy(),
        fake_ditto_copy(),
        binarycreator_step,
        success(""),
        hdiutil_step,
    ]);
    let built = build_suite(
        &fixture.request(Platform::MacOsArm, true),
        &fixture.env,
        &mut runner,
    )
    .expect("macos-arm nightly build");

    assert_eq!(built, expected_dmg);
    let tail = &runner.commands[runner.commands.len() - 3..];
    assert!(
        tail[0]
            .program
            .file_name()
            .and_then(OsStr::to_str)
            .is_some_and(|name| name.starts_with("binarycreator"))
    );
    assert_eq!(tail[1].program, PathBuf::from("codesign"));
    assert_eq!(
        tail[1].args[..3],
        [OsStr::new("--force"), OsStr::new("--sign"), OsStr::new("-")]
    );
    assert_eq!(tail[2].program, PathBuf::from("hdiutil"));
    assert_eq!(tail[2].args[0], OsStr::new("create"));
    assert!(
        tail[2]
            .args
            .iter()
            .any(|arg| arg == OsStr::new("Runvil Suite Nightly"))
    );
}

#[test]
fn linux_arm_allows_absent_teachpad_while_other_platforms_require_it() {
    let fixture = Fixture::new();
    populate_linux_assets(
        &fixture.assets,
        "runvil-aarch64-unknown-linux-gnu.tar.gz",
        false,
    );
    let expected = fixture.output.join("Runvil-Suite_aarch64-setup.run");

    let binarycreator_step = act(
        |command| {
            let packages = arg_after(command, "-p");
            assert!(packages.join("com.runvil.agent").is_dir());
            assert_agent_service_package(&packages);
            assert!(
                packages
                    .join("com.runvil.workshop/data/bin/Runvil-Workshop.AppImage")
                    .is_file()
            );
            assert!(
                packages
                    .join("com.runvil.workshop/data/icons/runvil-workshop.png")
                    .is_file()
            );
            assert!(
                packages
                    .join("com.runvil.assistant/data/bin/Runvil-Assistant.AppImage")
                    .is_file()
            );
            assert!(
                packages
                    .join("com.runvil.assistant/data/icons/runvil-assistant.png")
                    .is_file()
            );
            assert!(!packages.join("com.runvil.teachpad").exists());
            let out = PathBuf::from(command.args.last().expect("run path"));
            write_file(&out, b"run");
        },
        success(""),
    );
    let mut runner = FakeRunner::with_responses(vec![
        ifw_version_ok(),
        fake_tar_extract_agent("runvil"),
        binarycreator_step,
    ]);
    let built = build_suite(
        &fixture.request(Platform::LinuxArm, false),
        &fixture.env,
        &mut runner,
    )
    .expect("linux-arm build without teachpad");
    assert_eq!(built, expected);

    let linux_x64_fixture = Fixture::new();
    populate_linux_assets(
        &linux_x64_fixture.assets,
        "runvil-x86_64-unknown-linux-gnu.tar.gz",
        false,
    );
    let mut fail_runner =
        FakeRunner::with_responses(vec![ifw_version_ok(), fake_tar_extract_agent("runvil")]);
    let error = build_suite(
        &linux_x64_fixture.request(Platform::Linux, false),
        &linux_x64_fixture.env,
        &mut fail_runner,
    )
    .expect_err("linux x64 requires teachpad");
    assert!(error.contains("TeachPad"), "{error}");
}

#[test]
fn wrong_ifw_version_aborts_before_any_staging_commands() {
    let fixture = Fixture::new();
    populate_windows_assets(&fixture.assets, true);
    let mut runner =
        FakeRunner::with_responses(vec![success("IFW Version: 4.10.0, built with Qt 6.8.0.\n")]);

    let error = build_suite(
        &fixture.request(Platform::Windows, false),
        &fixture.env,
        &mut runner,
    )
    .expect_err("wrong IFW version");

    assert!(error.contains("4.10.0"), "{error}");
    assert!(error.contains("4.11.1"), "{error}");
    assert_eq!(runner.commands.len(), 1);
}

#[test]
fn failed_or_silent_binarycreator_reports_clear_error() {
    let fixture = Fixture::new();
    populate_linux_assets(
        &fixture.assets,
        "runvil-x86_64-unknown-linux-gnu.tar.gz",
        true,
    );
    let mut runner = FakeRunner::with_responses(vec![
        ifw_version_ok(),
        fake_tar_extract_agent("runvil"),
        failure("bad package.xml"),
    ]);
    let error = build_suite(
        &fixture.request(Platform::Linux, false),
        &fixture.env,
        &mut runner,
    )
    .expect_err("binarycreator failed");
    assert!(error.contains("binarycreator"), "{error}");
    assert!(error.contains("bad package.xml"), "{error}");

    let silent_fixture = Fixture::new();
    populate_linux_assets(
        &silent_fixture.assets,
        "runvil-x86_64-unknown-linux-gnu.tar.gz",
        true,
    );
    let mut silent_runner = FakeRunner::with_responses(vec![
        ifw_version_ok(),
        fake_tar_extract_agent("runvil"),
        success(""),
    ]);
    let silent_err = build_suite(
        &silent_fixture.request(Platform::Linux, false),
        &silent_fixture.env,
        &mut silent_runner,
    )
    .expect_err("silent binarycreator");
    assert!(silent_err.contains("wrote nothing"), "{silent_err}");
}

#[test]
fn macos_intel_extracts_dmg_assets_and_reports_codesign_and_spawn_failures() {
    let fixture = Fixture::new();
    write_file(
        &fixture.assets.join("runvil-x86_64-apple-darwin.tar.gz"),
        b"targz",
    );
    write_file(&fixture.assets.join("Runvil-Workshop_x64.dmg"), b"dmg");
    write_file(&fixture.assets.join("Runvil-Assistant_x64.dmg"), b"dmg");
    write_file(&fixture.assets.join("TeachPad_0.3.1_x64.dmg"), b"dmg");

    let mount_app = |app_name: &'static str| {
        act(
            move |command| {
                let mount = arg_after(command, "-mountpoint");
                write_file(
                    &mount.join(app_name).join("Contents").join("Info.plist"),
                    b"plist",
                );
            },
            success(""),
        )
    };
    let bc_step = act(
        |command| {
            let app = PathBuf::from(command.args.last().expect("app path"));
            write_file(&app.join("Contents").join("Info.plist"), b"ifw");
        },
        success(""),
    );
    let mut runner = FakeRunner::with_responses(vec![
        ifw_version_ok(),
        fake_tar_extract_agent("runvil"),
        mount_app("Runvil.app"),
        fake_ditto_copy(),
        success(""),
        mount_app("Runvil Assistant.app"),
        fake_ditto_copy(),
        success(""),
        mount_app("TeachPad.app"),
        fake_ditto_copy(),
        success(""),
        bc_step,
        failure("invalid signature"),
    ]);
    let error = build_suite(
        &fixture.request(Platform::MacOsIntel, false),
        &fixture.env,
        &mut runner,
    )
    .expect_err("codesign failure");
    assert!(error.contains("codesign"), "{error}");
    assert!(error.contains("invalid signature"), "{error}");

    let spawn_fixture = Fixture::new();
    let mut spawn_runner = FakeRunner::with_responses(vec![FakeResponse::SpawnFailed(
        std::io::ErrorKind::PermissionDenied,
        "permission denied",
    )]);
    let spawn_err = build_suite(
        &spawn_fixture.request(Platform::Linux, false),
        &spawn_fixture.env,
        &mut spawn_runner,
    )
    .expect_err("spawn failure");
    assert!(spawn_err.contains("could not start"), "{spawn_err}");
}

#[test]
fn linux_arm_includes_teachpad_when_asset_is_present() {
    let fixture = Fixture::new();
    populate_linux_assets(
        &fixture.assets,
        "runvil-aarch64-unknown-linux-gnu.tar.gz",
        true,
    );
    let bc_step = act(
        |command| {
            let packages = arg_after(command, "-p");
            assert!(
                packages
                    .join("com.runvil.teachpad/data/bin/TeachPad.AppImage")
                    .is_file()
            );
            assert!(
                packages
                    .join("com.runvil.teachpad/data/icons/teachpad.png")
                    .is_file()
            );
            let out = PathBuf::from(command.args.last().expect("run path"));
            write_file(&out, b"run");
        },
        success(""),
    );
    let mut runner = FakeRunner::with_responses(vec![
        ifw_version_ok(),
        fake_tar_extract_agent("runvil"),
        bc_step,
    ]);
    let built = build_suite(
        &fixture.request(Platform::LinuxArm, false),
        &fixture.env,
        &mut runner,
    )
    .expect("linux-arm with teachpad");
    assert_eq!(built, fixture.output.join("Runvil-Suite_aarch64-setup.run"));
}

#[test]
fn windows_zip_missing_expected_binary_returns_explicit_error() {
    let fixture = Fixture::new();
    write_file(
        &fixture.assets.join("runvil-x86_64-pc-windows-msvc.zip"),
        b"zip",
    );
    write_file(&fixture.assets.join("rv-workshop.exe"), b"workshop");
    // Legacy zip containing runvil-assistant.exe instead of rv-assistant.exe.
    write_file(
        &fixture
            .assets
            .join("runvil-assistant-x86_64-pc-windows-msvc.zip"),
        b"zip",
    );
    write_file(&fixture.assets.join("teachpad.exe"), b"teachpad");

    let extract_wrong_binary = act(
        |command| {
            let dest = arg_after(command, "-C");
            write_file(&dest.join("runvil-assistant.exe"), b"legacy-bin");
        },
        success(""),
    );
    let mut runner = FakeRunner::with_responses(vec![
        ifw_version_ok(),
        fake_tar_extract_agent("runvil.exe"),
        extract_wrong_binary,
    ]);
    let error = build_suite(
        &fixture.request(Platform::Windows, false),
        &fixture.env,
        &mut runner,
    )
    .expect_err("zip without rv-assistant.exe must fail");
    assert!(error.contains("rv-assistant.exe"), "{error}");
    assert!(error.contains("Runvil Assistant"), "{error}");
}

#[test]
fn macos_dmg_detaches_even_when_ditto_is_canceled() {
    let fixture = Fixture::new();
    write_file(
        &fixture.assets.join("runvil-aarch64-apple-darwin.tar.gz"),
        b"targz",
    );
    write_file(&fixture.assets.join("Runvil-Workshop_aarch64.dmg"), b"dmg");

    let mount_app = act(
        |command| {
            let mount = arg_after(command, "-mountpoint");
            write_file(
                &mount
                    .join("Runvil Workshop.app")
                    .join("Contents")
                    .join("Info.plist"),
                b"plist",
            );
        },
        success(""),
    );
    let mut runner = FakeRunner::with_responses(vec![
        ifw_version_ok(),
        fake_tar_extract_agent("runvil"),
        mount_app,
        FakeResponse::SpawnFailed(std::io::ErrorKind::Interrupted, "canceled"),
        success(""),
    ]);
    let error = build_suite(
        &fixture.request(Platform::MacOsArm, false),
        &fixture.env,
        &mut runner,
    )
    .expect_err("canceled ditto must fail");
    assert!(error.contains("canceled"), "{error}");
    assert!(
        runner.commands.iter().any(|cmd| {
            cmd.program == Path::new("hdiutil")
                && cmd
                    .args
                    .first()
                    .is_some_and(|arg| arg == OsStr::new("detach"))
        }),
        "hdiutil detach must still run after cancellation: {:?}",
        runner.commands
    );
}
