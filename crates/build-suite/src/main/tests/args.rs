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
                output_dir: PathBuf::from("out/dist"),
                qtifw_dir: None,
            }
        );
    }
}

#[test]
fn parses_nightly_and_optional_qtifw_dir() {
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
        "--output-dir",
        "out",
        "--qtifw-dir",
        "tools/ifw",
    ]))
    .expect("valid arguments with optional flags");

    assert!(parsed.nightly);
    assert_eq!(parsed.qtifw_dir, Some(PathBuf::from("tools/ifw")));
}

#[test]
fn rejects_missing_required_flags() {
    let required = [
        "--platform",
        "--version",
        "--assets",
        "--icons-dir",
        "--output-dir",
    ];
    let full = [
        ("--platform", "linux"),
        ("--version", "0.3.1"),
        ("--assets", "assets"),
        ("--icons-dir", "icons"),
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
fn rejects_invalid_platform_version_duplicates_and_unknown_args() {
    let bad_platform = parse_arguments(&args(&[
        "--platform",
        "freebsd",
        "--version",
        "0.3.1",
        "--assets",
        "a",
        "--icons-dir",
        "i",
        "--output-dir",
        "o",
    ]))
    .expect_err("unknown platform")
    .to_string();
    assert!(bad_platform.contains("freebsd"), "{bad_platform}");

    let bad_version = parse_arguments(&args(&[
        "--platform",
        "windows",
        "--version",
        "0.3.1 <bad>",
        "--assets",
        "a",
        "--icons-dir",
        "i",
        "--output-dir",
        "o",
    ]))
    .expect_err("invalid version")
    .to_string();
    assert!(bad_version.contains("--version"), "{bad_version}");

    let duplicate = parse_arguments(&args(&[
        "--platform",
        "linux",
        "--platform",
        "linux",
        "--version",
        "0.3.1",
        "--assets",
        "a",
        "--icons-dir",
        "i",
        "--output-dir",
        "o",
    ]))
    .expect_err("duplicate flag")
    .to_string();
    assert!(duplicate.contains("duplicate"), "{duplicate}");

    let unknown = parse_arguments(&args(&["--bogus"]))
        .expect_err("unknown flag")
        .to_string();
    assert!(unknown.contains("--bogus"), "{unknown}");

    let missing_value = parse_arguments(&args(&["--platform", "--nightly"]))
        .expect_err("missing flag value")
        .to_string();
    assert!(missing_value.contains("--platform"), "{missing_value}");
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
