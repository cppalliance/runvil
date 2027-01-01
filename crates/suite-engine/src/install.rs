//! End-to-end offline installation and in-place upgrade workflow.

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use suite_payload::{ComponentId, PayloadReader};

use crate::launchers::{create_launchers, install_uninstaller_stub, register_windows_uninstall};
use crate::path_env::add_to_user_path;
use crate::{
    CommandRunner, EngineError, EngineEvent, INSTALL_MANIFEST_FILE, InstallRequest,
    InstalledManifest, ProgressSink, UpgradeBlockReason, UpgradeResolution, resolve_components,
};

/// Installs or upgrades Runvil Suite from `payload` according to `request`.
///
/// # Errors
///
/// Returns an error if no components are selected, an upgrade conflict is
/// aborted, payload verification or extraction fails, or OS registration fails.
pub fn install(
    payload: &PayloadReader,
    request: &InstallRequest,
    runner: &mut impl CommandRunner,
    sink: &mut impl ProgressSink,
) -> Result<InstalledManifest, EngineError> {
    let available: Vec<ComponentId> = payload
        .manifest()
        .components
        .iter()
        .map(|entry| entry.id)
        .collect();
    let selected = resolve_components(&request.components, &available);
    if selected.is_empty() {
        return Err(EngineError::new(
            "at least one component must be selected for installation",
        ));
    }

    let bin_dir = request.target_dir.join("bin");
    let runvil_bin = bin_dir.join(if cfg!(windows) {
        "runvil.exe"
    } else {
        "runvil"
    });
    let state_file = std::env::temp_dir().join("runvil-upgrade-state.json");
    let is_upgrade = prepare_target(&runvil_bin, &request.target_dir, &state_file, runner, sink)?;

    let total_bytes: u64 = selected
        .iter()
        .filter_map(|id| payload.manifest().component(*id))
        .map(|entry| entry.installed_bytes)
        .sum();
    let (extracted_files, written_total) = extract_selected(
        payload,
        request,
        &selected,
        &bin_dir,
        total_bytes,
        runner,
        sink,
    )?;
    let launchers = register_launchers(request, &selected, runner, sink)?;

    let uninstaller_rel = finalize_install(
        payload,
        request,
        &selected,
        &runvil_bin,
        is_upgrade,
        &state_file,
        written_total,
        runner,
        sink,
    )?;

    let installed = InstalledManifest {
        schema_version: 1,
        version: payload.manifest().version.clone(),
        nightly: payload.manifest().nightly,
        install_dir: request.target_dir.to_string_lossy().into_owned(),
        components: selected,
        installed_bytes: written_total,
        files: extracted_files,
        launchers,
        uninstaller_rel,
    };
    write_install_manifest(&request.target_dir, &installed)?;
    emit_step(
        sink,
        4,
        "done",
        "Install complete",
        "All selected components verified",
        100,
    );
    Ok(installed)
}

fn prepare_target(
    runvil_bin: &Path,
    target_dir: &Path,
    state_file: &Path,
    runner: &mut impl CommandRunner,
    sink: &mut impl ProgressSink,
) -> Result<bool, EngineError> {
    let is_upgrade = runvil_bin.is_file();
    emit_step(
        sink,
        0,
        "running",
        "Preparing install directory\u{2026}",
        &target_dir.to_string_lossy(),
        8,
    );
    if is_upgrade {
        sink.emit(EngineEvent::Log {
            line: format!("existing install detected at {}", target_dir.display()),
        });
        run_prepare_upgrade(runvil_bin, target_dir, state_file, runner, sink)?;
    }
    fs::create_dir_all(target_dir).map_err(|error| {
        EngineError::new(format!("cannot create {}: {error}", target_dir.display()))
    })?;
    emit_step(
        sink,
        0,
        "done",
        "Install directory ready",
        &target_dir.to_string_lossy(),
        16,
    );
    Ok(is_upgrade)
}

fn extract_selected(
    payload: &PayloadReader,
    request: &InstallRequest,
    selected: &[ComponentId],
    bin_dir: &Path,
    total_bytes: u64,
    runner: &mut impl CommandRunner,
    sink: &mut impl ProgressSink,
) -> Result<(Vec<String>, u64), EngineError> {
    let mut written_total: u64 = 0;
    let mut extracted_files = Vec::new();

    emit_step(
        sink,
        1,
        "running",
        "Extracting Runvil Agent CLI\u{2026}",
        &bin_dir.to_string_lossy(),
        22,
    );
    if selected.contains(&ComponentId::Agent) {
        let extracted = extract_one(
            payload,
            ComponentId::Agent,
            &request.target_dir,
            total_bytes,
            &mut written_total,
            1,
            sink,
        )?;
        extracted_files.extend(extracted);
        if !request.skip_path_update {
            add_to_user_path(bin_dir, runner)?;
            sink.emit(EngineEvent::Log {
                line: format!("added {} to user PATH", bin_dir.display()),
            });
        }
    }
    emit_step(
        sink,
        1,
        "done",
        "Runvil Agent CLI ready",
        &bin_dir.to_string_lossy(),
        progress_pct(written_total, total_bytes).max(38),
    );

    emit_step(
        sink,
        2,
        "running",
        "Extracting desktop applications\u{2026}",
        "Assistant, Workshop, TeachPad",
        42,
    );
    for id in [
        ComponentId::Assistant,
        ComponentId::Workshop,
        ComponentId::TeachPad,
    ] {
        if selected.contains(&id) {
            let extracted = extract_one(
                payload,
                id,
                &request.target_dir,
                total_bytes,
                &mut written_total,
                2,
                sink,
            )?;
            extracted_files.extend(extracted);
        }
    }
    emit_step(
        sink,
        2,
        "done",
        "Desktop applications extracted",
        &request.target_dir.to_string_lossy(),
        76,
    );
    Ok((extracted_files, written_total))
}

fn register_launchers(
    request: &InstallRequest,
    selected: &[ComponentId],
    runner: &mut impl CommandRunner,
    sink: &mut impl ProgressSink,
) -> Result<Vec<String>, EngineError> {
    emit_step(
        sink,
        3,
        "running",
        "Creating application launchers\u{2026}",
        "Shortcuts & desktop entries",
        82,
    );
    let launchers = if request.skip_os_registration {
        Vec::new()
    } else {
        create_launchers(&request.target_dir, selected, runner)?
    };
    sink.emit(EngineEvent::Log {
        line: format!("registered {} application launcher(s)", launchers.len()),
    });
    emit_step(
        sink,
        3,
        "done",
        "Application launchers ready",
        &format!("{} launcher(s)", launchers.len()),
        88,
    );
    Ok(launchers)
}

#[expect(
    clippy::too_many_arguments,
    reason = "finalization receives the install context without bundling an extra struct"
)]
fn finalize_install(
    payload: &PayloadReader,
    request: &InstallRequest,
    selected: &[ComponentId],
    runvil_bin: &Path,
    is_upgrade: bool,
    state_file: &Path,
    written_total: u64,
    runner: &mut impl CommandRunner,
    sink: &mut impl ProgressSink,
) -> Result<String, EngineError> {
    emit_step(
        sink,
        4,
        "running",
        "Registering background service & uninstaller\u{2026}",
        "runvil service & uninstall manifest",
        92,
    );
    let uninstaller_rel = install_uninstaller_stub(
        &request.current_exe,
        payload.source(),
        &request.target_dir,
        runner,
    )?;
    if !request.skip_os_registration {
        register_windows_uninstall(
            &request.target_dir,
            payload.manifest(),
            &uninstaller_rel,
            written_total,
        )?;
    }
    configure_service(
        runvil_bin,
        selected,
        is_upgrade,
        state_file,
        request.skip_service_install,
        runner,
        sink,
    )?;
    Ok(uninstaller_rel)
}

pub(crate) fn run_prepare_upgrade(
    runvil_bin: &Path,
    target_dir: &Path,
    state_file: &Path,
    runner: &mut impl CommandRunner,
    sink: &mut impl ProgressSink,
) -> Result<(), EngineError> {
    let args = vec![
        OsString::from("service"),
        OsString::from("prepare-upgrade"),
        OsString::from("--install-dir"),
        target_dir.as_os_str().to_owned(),
        OsString::from("--state-file"),
        state_file.as_os_str().to_owned(),
    ];
    loop {
        let output = runner.run(runvil_bin, &args).map_err(|error| {
            EngineError::new(format!(
                "cannot start {} service prepare-upgrade: {error}",
                runvil_bin.display()
            ))
        })?;
        match output.code {
            0 => return Ok(()),
            3 => {
                let detail = output.combined_output();
                sink.emit(EngineEvent::UpgradeBlocked {
                    reason: UpgradeBlockReason::AgentBusy,
                    detail: detail.clone(),
                });
                if sink.on_upgrade_blocked(UpgradeBlockReason::AgentBusy, &detail)
                    == UpgradeResolution::Abort
                {
                    return Err(EngineError::new(
                        "aborted while Runvil Agent has active work in progress",
                    ));
                }
            }
            4 => {
                let detail = output.combined_output();
                sink.emit(EngineEvent::UpgradeBlocked {
                    reason: UpgradeBlockReason::OpenApps,
                    detail: detail.clone(),
                });
                if sink.on_upgrade_blocked(UpgradeBlockReason::OpenApps, &detail)
                    == UpgradeResolution::Abort
                {
                    return Err(EngineError::new(
                        "aborted while Runvil desktop applications are still open",
                    ));
                }
            }
            other => {
                return Err(EngineError::new(format!(
                    "runvil service prepare-upgrade exited with status {other}: {}",
                    output.combined_output()
                )));
            }
        }
    }
}

fn progress_pct(written: u64, total: u64) -> u8 {
    written
        .saturating_mul(56)
        .checked_div(total)
        .map_or(20, |ratio| {
            u8::try_from(20_u64.saturating_add(ratio).min(76)).unwrap_or(76)
        })
}

fn extract_one(
    payload: &PayloadReader,
    id: ComponentId,
    target_dir: &Path,
    total_bytes: u64,
    written_total: &mut u64,
    step_index: usize,
    sink: &mut impl ProgressSink,
) -> Result<Vec<String>, EngineError> {
    sink.emit(EngineEvent::Log {
        line: format!("verifying and extracting {}", id.display_name()),
    });
    let mut last_pct: u8 = 0;
    let extracted = payload
        .extract_component_to(id, target_dir, |delta| {
            *written_total = written_total.saturating_add(delta);
            if total_bytes > 0 {
                let pct = progress_pct(*written_total, total_bytes);
                if pct >= last_pct.saturating_add(2) {
                    last_pct = pct;
                    emit_step(
                        sink,
                        step_index,
                        "running",
                        &format!("Extracting {}\u{2026}", id.display_name()),
                        id.as_str(),
                        pct,
                    );
                }
            }
        })
        .map_err(|error| EngineError::new(error.to_string()))?;
    sink.emit(EngineEvent::Log {
        line: format!(
            "extracted {} ({} files, {} bytes)",
            id.display_name(),
            extracted.files.len(),
            extracted.bytes_written
        ),
    });
    Ok(extracted.files)
}

fn configure_service(
    runvil_bin: &Path,
    selected: &[ComponentId],
    is_upgrade: bool,
    state_file: &Path,
    skip_service_install: bool,
    runner: &mut impl CommandRunner,
    sink: &mut impl ProgressSink,
) -> Result<(), EngineError> {
    if !runvil_bin.is_file() {
        return Ok(());
    }
    if is_upgrade {
        let out = runner
            .run(
                runvil_bin,
                &[
                    OsString::from("service"),
                    OsString::from("finish-upgrade"),
                    OsString::from("--state-file"),
                    state_file.as_os_str().to_owned(),
                ],
            )
            .map_err(|error| {
                EngineError::new(format!("cannot run service finish-upgrade: {error}"))
            })?;
        if !out.success() {
            return Err(EngineError::new(format!(
                "runvil service finish-upgrade failed ({}): {}",
                out.code,
                out.combined_output()
            )));
        }
        sink.emit(EngineEvent::Log {
            line: "completed background service upgrade".to_owned(),
        });
        return Ok(());
    }

    if !selected.contains(&ComponentId::AgentService) || skip_service_install {
        sink.emit(EngineEvent::Log {
            line: "skipped background service auto-start registration".to_owned(),
        });
        return Ok(());
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let probe = runner.run(
            Path::new("systemctl"),
            &[OsString::from("--user"), OsString::from("show-environment")],
        );
        if !matches!(probe, Ok(ref res) if res.success()) {
            sink.emit(EngineEvent::Log {
                line: "systemd --user unavailable; daemon will auto-start on demand".to_owned(),
            });
            return Ok(());
        }
    }

    let out = runner
        .run(
            runvil_bin,
            &[OsString::from("service"), OsString::from("install")],
        )
        .map_err(|error| EngineError::new(format!("cannot run service install: {error}")))?;
    if !out.success() {
        return Err(EngineError::new(format!(
            "runvil service install failed ({}): {}",
            out.code,
            out.combined_output()
        )));
    }
    sink.emit(EngineEvent::Log {
        line: "registered Runvil background service".to_owned(),
    });
    Ok(())
}

fn write_install_manifest(
    target_dir: &Path,
    manifest: &InstalledManifest,
) -> Result<(), EngineError> {
    let json = serde_json::to_string_pretty(manifest)
        .map_err(|error| EngineError::new(format!("cannot serialize install manifest: {error}")))?;
    let path = target_dir.join(INSTALL_MANIFEST_FILE);
    fs::write(&path, json)
        .map_err(|error| EngineError::new(format!("cannot write {}: {error}", path.display())))
}

pub(crate) fn emit_step(
    sink: &mut impl ProgressSink,
    index: usize,
    status: &'static str,
    title: &str,
    detail: &str,
    percent: u8,
) {
    sink.emit(EngineEvent::Step {
        index,
        status,
        title: title.to_owned(),
        detail: detail.to_owned(),
        percent,
    });
}
