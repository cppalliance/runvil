//! Clean manifest-driven uninstaller preserving `~/.runvil` and OS keyring data.

use std::cmp::Reverse;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;

use crate::install::{emit_step, run_prepare_upgrade, write_install_manifest};
use crate::launchers::{remove_launchers, remove_windows_uninstall};
use crate::path_env::remove_from_user_path;
use crate::{
    CommandRunner, EngineError, EngineEvent, INSTALL_MANIFEST_FILE, InstalledManifest,
    ProgressSink, UninstallRequest, read_installed_manifest,
};

/// Uninstalls Runvil Suite from `request.target_dir` while preserving `~/.runvil`.
///
/// # Errors
///
/// Returns an error if the install manifest cannot be read, an open-app
/// conflict is aborted by the user, or any installed file cannot be removed.
pub fn uninstall(
    request: &UninstallRequest,
    runner: &mut impl CommandRunner,
    sink: &mut impl ProgressSink,
) -> Result<(), EngineError> {
    let manifest = read_installed_manifest(&request.target_dir)?;
    let bin_dir = request.target_dir.join("bin");
    let runvil_bin = bin_dir.join(if cfg!(windows) {
        "runvil.exe"
    } else {
        "runvil"
    });

    stop_running_apps_and_service(&runvil_bin, &request.target_dir, runner, sink)?;
    let remaining_launchers = clean_path_and_launchers(request, &bin_dir, &manifest, runner, sink);
    remove_files_and_registration(request, &manifest, &remaining_launchers, sink)
}

fn stop_running_apps_and_service(
    runvil_bin: &Path,
    target_dir: &Path,
    runner: &mut impl CommandRunner,
    sink: &mut impl ProgressSink,
) -> Result<(), EngineError> {
    let state_file = std::env::temp_dir().join("runvil-uninstall-state.json");
    emit_step(
        sink,
        0,
        "running",
        "Checking for open applications\u{2026}",
        "Workshop, Assistant, TeachPad",
        15,
    );
    if runvil_bin.is_file() {
        run_prepare_upgrade(runvil_bin, target_dir, &state_file, runner, sink)?;
        let _ = fs::remove_file(&state_file);
    }
    emit_step(
        sink,
        0,
        "done",
        "No blocking Runvil processes",
        "Ready to uninstall",
        22,
    );

    emit_step(
        sink,
        1,
        "running",
        "Stopping background service\u{2026}",
        "runvil service uninstall",
        38,
    );
    if runvil_bin.is_file() {
        let _ = runner.run(
            runvil_bin,
            &[OsString::from("service"), OsString::from("uninstall")],
        );
        sink.emit(EngineEvent::Log {
            line: "unregistered Runvil background service".to_owned(),
        });
    }
    emit_step(
        sink,
        1,
        "done",
        "Background service removed",
        "runvil service uninstall",
        46,
    );
    Ok(())
}

fn clean_path_and_launchers(
    request: &UninstallRequest,
    bin_dir: &Path,
    manifest: &InstalledManifest,
    runner: &mut impl CommandRunner,
    sink: &mut impl ProgressSink,
) -> Vec<String> {
    emit_step(
        sink,
        2,
        "running",
        "Removing PATH entry & launchers\u{2026}",
        "Shortcuts, shell profiles, desktop entries",
        60,
    );
    if !request.skip_path_update {
        let _ = remove_from_user_path(bin_dir, runner);
    }
    let remaining_launchers = remove_launchers(&manifest.launchers);
    let removed_count = manifest
        .launchers
        .len()
        .saturating_sub(remaining_launchers.len());
    sink.emit(EngineEvent::Log {
        line: format!("removed {removed_count} launcher(s) and cleaned PATH"),
    });
    emit_step(
        sink,
        2,
        "done",
        "PATH & launchers cleaned",
        "User profile untouched",
        68,
    );
    remaining_launchers
}

fn remove_files_and_registration(
    request: &UninstallRequest,
    manifest: &InstalledManifest,
    remaining_launchers: &[String],
    sink: &mut impl ProgressSink,
) -> Result<(), EngineError> {
    emit_step(
        sink,
        3,
        "running",
        "Removing installed binaries\u{2026}",
        &request.target_dir.to_string_lossy(),
        80,
    );
    let (remaining_files, mut errors) =
        remove_files_and_prune_dirs(&request.target_dir, &manifest.files);
    for launcher in remaining_launchers {
        errors.push(format!("launcher {launcher}: could not remove"));
    }
    if !errors.is_empty() {
        let mut updated = manifest.clone();
        updated.files = remaining_files;
        updated.launchers = remaining_launchers.to_vec();
        let _ = write_install_manifest(&request.target_dir, &updated);
        return Err(EngineError::new(format!(
            "failed to remove {} installed item(s); close any process using them and retry ({})",
            errors.len(),
            errors.join("; ")
        )));
    }
    sink.emit(EngineEvent::Log {
        line: format!(
            "removed {} installed file(s); preserved ~/.runvil",
            manifest.files.len()
        ),
    });
    emit_step(
        sink,
        3,
        "done",
        "Installed binaries removed",
        "~/.runvil preserved",
        88,
    );

    emit_step(
        sink,
        4,
        "running",
        "Cleaning up install registration\u{2026}",
        INSTALL_MANIFEST_FILE,
        95,
    );
    if !request.skip_os_registration {
        remove_windows_uninstall();
    }
    let _ = fs::remove_file(request.target_dir.join(INSTALL_MANIFEST_FILE));
    cleanup_stub_and_root(
        &request.target_dir,
        &manifest.uninstaller_rel,
        &request.current_exe,
    );
    emit_step(
        sink,
        4,
        "done",
        "Uninstall complete",
        "Personal data in ~/.runvil preserved",
        100,
    );
    Ok(())
}

pub(crate) fn remove_files_and_prune_dirs(
    target_dir: &Path,
    rel_files: &[String],
) -> (Vec<String>, Vec<String>) {
    let mut dirs = Vec::new();
    let mut remaining = Vec::new();
    let mut errors = Vec::new();
    for rel in rel_files {
        let full = target_dir.join(rel);
        match fs::remove_file(&full) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                remaining.push(rel.clone());
                errors.push(format!("{rel}: {error}"));
                continue;
            }
        }
        let mut cursor = full.parent();
        while let Some(dir) = cursor {
            if dir == target_dir {
                break;
            }
            dirs.push(dir.to_path_buf());
            cursor = dir.parent();
        }
    }
    dirs.sort_by_key(|path| Reverse(path.as_os_str().len()));
    dirs.dedup();
    for dir in dirs {
        let _ = fs::remove_dir(&dir);
    }
    (remaining, errors)
}

fn cleanup_stub_and_root(target_dir: &Path, uninstaller_rel: &str, current_exe: &Path) {
    if !uninstaller_rel.is_empty() {
        let stub_path = target_dir.join(uninstaller_rel);
        if !same_path(&stub_path, target_dir) {
            let running_from_stub =
                same_path(&stub_path, current_exe) || current_exe.starts_with(&stub_path);
            if !running_from_stub || cfg!(unix) {
                if stub_path.is_dir() {
                    let _ = fs::remove_dir_all(&stub_path);
                } else {
                    let _ = fs::remove_file(&stub_path);
                }
            }
        }
    }
    let _ = fs::remove_dir(target_dir);
}

/// On Windows, spawns a detached `cmd.exe` command that deletes the running
/// `uninstall.exe` and removes the now-empty install root right after exit.
pub fn schedule_self_delete(target_dir: &Path, current_exe: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;

        if !current_exe.starts_with(target_dir) {
            return;
        }
        let exe_win = current_exe.to_string_lossy().replace('/', "\\");
        let dir_win = target_dir.to_string_lossy().replace('/', "\\");
        let cmd_str = format!(
            "ping 127.0.0.1 -n 2 >NUL & del /F /Q \"{exe_win}\" >NUL 2>&1 & rmdir \"{dir_win}\" >NUL 2>&1"
        );
        let _ = Command::new("cmd.exe")
            .args(["/C", &cmd_str])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = (target_dir, current_exe);
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}
