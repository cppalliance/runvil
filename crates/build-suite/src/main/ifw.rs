//! Qt Installer Framework 4.11.1 discovery, version checking, and command builders.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use crate::{CommandSpec, OutputMode};

/// The pinned Qt IFW release required for Runvil Suite installers.
pub(crate) const IFW_VERSION: &str = "4.11.1";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Ifw {
    pub(crate) binarycreator: PathBuf,
    pub(crate) installerbase: PathBuf,
}

/// Appends the platform executable suffix (`.exe` on Windows, empty on Unix).
pub(crate) fn exe_name(stem: &str) -> String {
    format!("{stem}{}", std::env::consts::EXE_SUFFIX)
}

/// Locates Qt IFW from `--qtifw-dir`, then `QTIFWDIR`, then `PATH`.
///
/// An explicit `--qtifw-dir` or non-empty `QTIFWDIR` never falls back to `PATH`,
/// so a stale configuration cannot silently pick a different installation.
pub(crate) fn locate(
    cli_qtifw_dir: Option<&Path>,
    env_qtifw_dir: Option<&OsStr>,
    path: Option<&OsStr>,
    cwd: &Path,
) -> Result<Ifw, String> {
    if let Some(dir) = cli_qtifw_dir.filter(|dir| !dir.as_os_str().is_empty()) {
        return locate_in_dir(dir, "--qtifw-dir", cwd);
    }
    if let Some(dir) = env_qtifw_dir.filter(|dir| !dir.is_empty()) {
        return locate_in_dir(Path::new(dir), "QTIFWDIR", cwd);
    }
    let tool = exe_name("binarycreator");
    let found = path
        .into_iter()
        .flat_map(std::env::split_paths)
        .map(|entry| cwd.join(entry).join(&tool))
        .find(|candidate| is_regular_file(candidate));
    match found {
        Some(binarycreator) => {
            let bin = binarycreator
                .parent()
                .map_or_else(PathBuf::new, Path::to_path_buf);
            beside(binarycreator, &bin)
        }
        None => Err(format!(
            "Qt IFW {IFW_VERSION} not found: --qtifw-dir and QTIFWDIR are unset and no {tool} \
             is on PATH; pass --qtifw-dir or set QTIFWDIR to the IFW {IFW_VERSION} directory \
             holding bin/"
        )),
    }
}

fn locate_in_dir(dir: &Path, source: &str, cwd: &Path) -> Result<Ifw, String> {
    let bin = cwd.join(dir).join("bin");
    let binarycreator = bin.join(exe_name("binarycreator"));
    if !is_regular_file(&binarycreator) {
        return Err(format!(
            "Qt IFW {IFW_VERSION} not found: {source} is {}, which holds no {}; point {source} \
             at the IFW {IFW_VERSION} directory holding bin/",
            dir.display(),
            binarycreator.display()
        ));
    }
    beside(binarycreator, &bin)
}

fn beside(binarycreator: PathBuf, bin: &Path) -> Result<Ifw, String> {
    let installerbase = bin.join(exe_name("installerbase"));
    if is_regular_file(&installerbase) {
        Ok(Ifw {
            binarycreator,
            installerbase,
        })
    } else {
        Err(format!(
            "Qt IFW is incomplete: {} has no installerbase beside it at {}",
            binarycreator.display(),
            installerbase.display()
        ))
    }
}

fn is_regular_file(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.is_file())
}

pub(crate) fn version_command(ifw: &Ifw, cwd: &Path) -> CommandSpec {
    CommandSpec {
        program: ifw.installerbase.clone(),
        args: vec![OsString::from("--version")],
        current_dir: cwd.to_path_buf(),
        envs: Vec::new(),
        output_mode: OutputMode::Capture,
    }
}

/// Checks `installerbase --version` output for the exact pinned IFW version.
pub(crate) fn check_version(ifw: &Ifw, printed: &str) -> Result<(), String> {
    let found = printed
        .lines()
        .find_map(|line| line.trim().strip_prefix("IFW Version: "))
        .map(|rest| rest.split([',', ' ']).next().unwrap_or_default());
    match found {
        Some(IFW_VERSION) => Ok(()),
        Some(found) => Err(format!(
            "Qt IFW {found} found at {}, {IFW_VERSION} required; install IFW {IFW_VERSION} \
             and point --qtifw-dir or QTIFWDIR at it",
            ifw.installerbase.display()
        )),
        None => Err(format!(
            "Qt IFW version check: `{} --version` printed no `IFW Version:` line; IFW \
             {IFW_VERSION} required",
            ifw.installerbase.display()
        )),
    }
}

pub(crate) fn binarycreator_command(ifw: &Ifw, stage: &Path, output: &Path) -> CommandSpec {
    let args = vec![
        OsString::from("--offline-only"),
        OsString::from("--af"),
        OsString::from("tar"),
        OsString::from("-c"),
        stage.join("config").join("config.xml").into_os_string(),
        OsString::from("-p"),
        stage.join("packages").into_os_string(),
        output.as_os_str().to_owned(),
    ];
    CommandSpec {
        program: ifw.binarycreator.clone(),
        args,
        current_dir: stage.to_path_buf(),
        envs: Vec::new(),
        output_mode: OutputMode::Inherit,
    }
}

pub(crate) fn adhoc_sign_command(app: &Path) -> CommandSpec {
    let mut args = ["--force", "--sign", "-"].map(OsString::from).to_vec();
    args.push(app.as_os_str().to_owned());
    CommandSpec {
        program: PathBuf::from("codesign"),
        args,
        current_dir: app.parent().map_or_else(PathBuf::new, Path::to_path_buf),
        envs: Vec::new(),
        output_mode: OutputMode::Inherit,
    }
}

pub(crate) fn hdiutil_create_command(title: &str, app_folder: &Path, dmg: &Path) -> CommandSpec {
    let mut args = vec![
        OsString::from("create"),
        OsString::from("-volname"),
        OsString::from(title),
        OsString::from("-srcfolder"),
        app_folder.as_os_str().to_owned(),
    ];
    args.extend(["-fs", "HFS+", "-format", "UDZO", "-ov"].map(OsString::from));
    args.push(dmg.as_os_str().to_owned());
    CommandSpec {
        program: PathBuf::from("hdiutil"),
        args,
        current_dir: app_folder.to_path_buf(),
        envs: Vec::new(),
        output_mode: OutputMode::Inherit,
    }
}

/// Formats `seconds` since the Unix epoch as `YYYY-MM-DD` in UTC for IFW `ReleaseDate`.
pub(crate) fn utc_date(seconds: u64) -> String {
    // Howard Hinnant's days-to-civil algorithm on the proleptic Gregorian calendar.
    let days = seconds / 86_400 + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}
