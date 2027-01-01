//! Unit tests for Qt IFW 4.11.1 discovery, version checks, and command builders.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{fake_ifw, write_file};
use crate::ifw::{self, IFW_VERSION, Ifw};

#[test]
fn cli_qtifw_dir_wins_over_env_and_path() {
    let temp = tempfile::tempdir().expect("tempdir");
    let cli = fake_ifw(&temp.path().join("cli"));
    let env = fake_ifw(&temp.path().join("env"));
    let on_path = fake_ifw(&temp.path().join("path"));
    let path = std::env::join_paths([on_path.join("bin")]).expect("PATH");

    let found = ifw::locate(Some(&cli), Some(env.as_os_str()), Some(&path), temp.path())
        .expect("locate via cli");

    assert_eq!(
        found.binarycreator,
        cli.join("bin").join(ifw::exe_name("binarycreator"))
    );
    assert_eq!(
        found.installerbase,
        cli.join("bin").join(ifw::exe_name("installerbase"))
    );
}

#[test]
fn env_qtifw_dir_wins_over_path_and_stale_dir_does_not_fall_back() {
    let temp = tempfile::tempdir().expect("tempdir");
    let env = fake_ifw(&temp.path().join("env"));
    let on_path = fake_ifw(&temp.path().join("path"));
    let path = std::env::join_paths([on_path.join("bin")]).expect("PATH");

    let found = ifw::locate(None, Some(env.as_os_str()), Some(&path), temp.path())
        .expect("locate via QTIFWDIR");
    assert_eq!(
        found.binarycreator,
        env.join("bin").join(ifw::exe_name("binarycreator"))
    );

    let stale = temp.path().join("stale");
    std::fs::create_dir_all(stale.join("bin")).expect("stale bin");
    let error = ifw::locate(None, Some(stale.as_os_str()), Some(&path), temp.path())
        .expect_err("stale QTIFWDIR");
    assert!(error.contains("QTIFWDIR"), "{error}");

    let cli_error = ifw::locate(
        Some(&stale),
        Some(env.as_os_str()),
        Some(&path),
        temp.path(),
    )
    .expect_err("stale --qtifw-dir");
    assert!(cli_error.contains("--qtifw-dir"), "{cli_error}");
}

#[test]
fn path_search_skips_directories_and_missing_ifw_reports_guidance() {
    let temp = tempfile::tempdir().expect("tempdir");
    let dir_named_bin = temp.path().join("dir-entry");
    std::fs::create_dir_all(dir_named_bin.join(ifw::exe_name("binarycreator")))
        .expect("directory named binarycreator");
    let real = fake_ifw(&temp.path().join("real"));
    let path = std::env::join_paths([dir_named_bin, real.join("bin")]).expect("PATH");

    let found = ifw::locate(None, None, Some(&path), temp.path()).expect("locate via PATH");
    assert_eq!(
        found.binarycreator,
        real.join("bin").join(ifw::exe_name("binarycreator"))
    );

    for env in [None, Some(OsString::new())] {
        let error = ifw::locate(None, env.as_deref(), None, temp.path()).expect_err("no IFW");
        assert!(error.contains(IFW_VERSION), "{error}");
        assert!(error.contains("QTIFWDIR"), "{error}");
        assert!(error.contains("PATH"), "{error}");
    }

    let lone = temp.path().join("lone");
    write_file(
        &lone.join("bin").join(ifw::exe_name("binarycreator")),
        b"ifw",
    );
    let error =
        ifw::locate(Some(&lone), None, None, temp.path()).expect_err("missing installerbase");
    assert!(error.contains("installerbase"), "{error}");
}

#[test]
fn relative_qtifw_paths_resolve_against_cwd() {
    let temp = tempfile::tempdir().expect("tempdir");
    let ifw_dir = fake_ifw(&temp.path().join("tools"));
    let rel = Path::new("tools").join("qtifw");

    let found = ifw::locate(Some(&rel), None, None, temp.path()).expect("relative --qtifw-dir");
    assert!(found.binarycreator.is_absolute());
    assert_eq!(
        found.binarycreator,
        ifw_dir.join("bin").join(ifw::exe_name("binarycreator"))
    );
}

#[test]
fn check_version_enforces_exact_ifw_4_11_1() {
    let ifw = Ifw {
        binarycreator: PathBuf::from("/opt/ifw/bin/binarycreator"),
        installerbase: PathBuf::from("/opt/ifw/bin/installerbase"),
    };
    ifw::check_version(
        &ifw,
        "IFW Version: 4.11.1, built with Qt 6.9.3.\nBuild date: Dec 02 2026\n",
    )
    .expect("exact pinned version");

    let wrong = ifw::check_version(&ifw, "IFW Version: 4.10.0, built with Qt 6.8.0.\n")
        .expect_err("wrong version");
    assert!(wrong.contains("4.10.0"), "{wrong}");
    assert!(wrong.contains("4.11.1"), "{wrong}");

    let missing = ifw::check_version(&ifw, "Usage: installerbase\n").expect_err("missing line");
    assert!(missing.contains("IFW Version:"), "{missing}");
}

#[test]
fn utc_date_formats_unix_timestamps() {
    assert_eq!(ifw::utc_date(0), "1970-01-01");
    assert_eq!(ifw::utc_date(1_798_675_200), "2026-12-31");
}
