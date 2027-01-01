//! Unit tests for `cargo suite` CLI argument parsing and platform metadata.

use std::path::PathBuf;

use crate::args::{Platform, SuiteRequest, parse_arguments};

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn parses_all_five_platforms_with_required_flags() {
    let cases = [
        ("windows", Platform::Windows),
        ("macos-arm", Platform::MacOsArm),
        ("macos-intel", Platform::MacOsIntel),
        ("linux", Platform::Linux),
        ("linux-arm", Platform::LinuxArm),
    ];
    for (flag, expected) in cases {
        let parsed = parse_arguments(&args(&[
            "--platform",
            flag,
            "--version",
            "0.3.1",
            "--assets",
            "in/assets",
            "--icons-dir",
            "in/icons",
            "--stub",
            "in/stub",
            "--output-dir",
            "out/dist",
        ]))
        .expect("valid arguments");
        assert_eq!(
            parsed,
            SuiteRequest {
                platform: expected,
                version: "0.3.1".to_owned(),
                nightly: false,
                assets: PathBuf::from("in/assets"),
                icons_dir: PathBuf::from("in/icons"),
                stub: PathBuf::from("in/stub"),
                output_dir: PathBuf::from("out/dist"),
            }
        );
    }
}

#[test]
fn parses_nightly_flag() {
    let parsed = parse_arguments(&args(&[
        "--platform",
        "macos-arm",
        "--version",
        "0.4.0",
        "--nightly",
        "--assets",
        "assets",
        "--icons-dir",
        "icons",
        "--stub",
        "bin/stub",
        "--output-dir",
        "out",
    ]))
    .expect("valid arguments");

    assert!(parsed.nightly);
    assert_eq!(parsed.stub, PathBuf::from("bin/stub"));
}

#[test]
fn rejects_missing_required_flags() {
    let required = [
        "--platform",
        "--version",
        "--assets",
        "--icons-dir",
        "--stub",
        "--output-dir",
    ];
    let full = [
        ("--platform", "linux"),
        ("--version", "0.3.1"),
        ("--assets", "assets"),
        ("--icons-dir", "icons"),
        ("--stub", "stub"),
        ("--output-dir", "out"),
    ];
    for missing in required {
        let mut list = Vec::new();
        for (flag, value) in full {
            if flag != missing {
                list.push(flag.to_owned());
                list.push(value.to_owned());
            }
        }
        let error = parse_arguments(&list)
            .expect_err("missing required flag")
            .to_string();
        assert!(error.contains(missing), "expected {missing} in: {error}");
    }
}

#[test]
fn installer_filenames_match_release_and_nightly_conventions() {
    let expected = [
        (
            Platform::Windows,
            "Runvil-Suite_x64-setup.exe",
            "Runvil-Suite-Nightly_x64-setup.exe",
        ),
        (
            Platform::MacOsArm,
            "Runvil-Suite_aarch64-setup.dmg",
            "Runvil-Suite-Nightly_aarch64-setup.dmg",
        ),
        (
            Platform::MacOsIntel,
            "Runvil-Suite_x64-setup.dmg",
            "Runvil-Suite-Nightly_x64-setup.dmg",
        ),
        (
            Platform::Linux,
            "Runvil-Suite_amd64-setup.run",
            "Runvil-Suite-Nightly_amd64-setup.run",
        ),
        (
            Platform::LinuxArm,
            "Runvil-Suite_aarch64-setup.run",
            "Runvil-Suite-Nightly_aarch64-setup.run",
        ),
    ];
    for (platform, stable, nightly) in expected {
        assert_eq!(platform.installer_filename(false), stable);
        assert_eq!(platform.installer_filename(true), nightly);
    }
}
