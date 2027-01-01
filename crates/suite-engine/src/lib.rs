//! Headless install, upgrade, and uninstall logic for Runvil Suite.
//!
//! All filesystem, PATH, launcher, registry, and service operations run through
//! this crate so both `--silent` CLI mode and the WebView GUI share one code
//! path and unit tests run headlessly via [`CommandRunner`].

mod install;
mod launchers;
mod path_env;
mod runner;
mod uninstall;

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use suite_payload::ComponentId;

pub use install::install;
pub use runner::{CommandOutput, CommandRunner, SystemCommandRunner};
pub use uninstall::{schedule_self_delete, uninstall};

/// Manifest file name written inside the target install root.
pub const INSTALL_MANIFEST_FILE: &str = "install-manifest.json";

/// Parameters for installing or upgrading Runvil Suite.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstallRequest {
    /// Target installation directory.
    pub target_dir: PathBuf,
    /// Components requested by the user (dependencies are added automatically).
    pub components: Vec<ComponentId>,
    /// Path to the currently running installer executable.
    pub current_exe: PathBuf,
    /// Whether to skip modifying the user's global PATH (useful for isolated tests).
    pub skip_path_update: bool,
    /// Whether to skip writing OS shortcuts, desktop entries, and Windows Uninstall keys.
    pub skip_os_registration: bool,
    /// Whether to skip running `runvil service install` (defaults to env `RUNVIL_SKIP_SERVICE_INSTALL == "1"`).
    pub skip_service_install: bool,
}

/// Parameters for uninstalling Runvil Suite.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UninstallRequest {
    /// Target installation directory holding `install-manifest.json`.
    pub target_dir: PathBuf,
    /// Path to the currently running uninstaller executable.
    pub current_exe: PathBuf,
    /// Whether to skip modifying the user's global PATH.
    pub skip_path_update: bool,
    /// Whether to skip touching global OS Uninstall registry keys.
    pub skip_os_registration: bool,
}

/// Record saved at `<target_dir>/install-manifest.json` after installation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct InstalledManifest {
    /// Manifest schema version (currently `1`).
    pub schema_version: u32,
    /// Installed Suite version string.
    pub version: String,
    /// Whether this was a nightly install.
    pub nightly: bool,
    /// Absolute target installation root.
    pub install_dir: String,
    /// Components installed.
    pub components: Vec<ComponentId>,
    /// Total installed size in bytes.
    pub installed_bytes: u64,
    /// Relative paths (using `/` separators) extracted into `install_dir`.
    pub files: Vec<String>,
    /// Absolute paths to OS launcher files (Windows `.lnk` or Linux `.desktop`) to remove on uninstall.
    pub launchers: Vec<String>,
    /// Relative path to the installed uninstaller stub (`uninstall.exe`, `uninstall`, or `Uninstall Runvil.app`).
    pub uninstaller_rel: String,
}

/// Reason an in-place upgrade or uninstall cannot proceed yet.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpgradeBlockReason {
    /// `runvil service prepare-upgrade` returned exit code `3` (active work).
    AgentBusy,
    /// `runvil service prepare-upgrade` returned exit code `4` (open desktop apps).
    OpenApps,
}

/// User decision returned from [`ProgressSink::on_upgrade_blocked`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpgradeResolution {
    /// Retry `runvil service prepare-upgrade`.
    Retry,
    /// Abort the install or uninstall cleanly.
    Abort,
}

/// Structured progress events emitted to CLI logs or the WebView UI.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum EngineEvent {
    /// Updates one checklist step's state (`pending`, `running`, `done`).
    Step {
        /// Zero-based step index in the UI checklist.
        index: usize,
        /// Step status label.
        status: &'static str,
        /// Primary banner title.
        title: String,
        /// Secondary monospace subtitle.
        detail: String,
        /// Overall completion percentage (`0..=100`).
        percent: u8,
    },
    /// Appends one line to the collapsible detail log.
    Log {
        /// Single log message line.
        line: String,
    },
    /// Notifies the UI that an existing Runvil process is blocking the operation.
    UpgradeBlocked {
        /// Whether Agent is busy or desktop apps are open.
        reason: UpgradeBlockReason,
        /// Diagnostic output captured from `runvil service prepare-upgrade`.
        detail: String,
    },
}

/// Callback sink receiving engine progress events and interactive conflict prompts.
pub trait ProgressSink {
    /// Delivers a progress or log event.
    fn emit(&mut self, event: EngineEvent);

    /// Called when `prepare-upgrade` reports active jobs or open desktop apps.
    fn on_upgrade_blocked(&mut self, reason: UpgradeBlockReason, detail: &str)
    -> UpgradeResolution;
}

/// Headless progress sink that prints log lines to stderr and aborts on conflicts.
#[derive(Debug, Default)]
pub struct SilentProgressSink;

impl ProgressSink for SilentProgressSink {
    fn emit(&mut self, event: EngineEvent) {
        match event {
            EngineEvent::Step {
                title,
                detail,
                percent,
                ..
            } => {
                eprintln!("[{percent:3}%] {title} ({detail})");
            }
            EngineEvent::Log { line } => {
                eprintln!("       {line}");
            }
            EngineEvent::UpgradeBlocked { reason, detail } => {
                eprintln!("blocked ({reason:?}): {detail}");
            }
        }
    }

    fn on_upgrade_blocked(
        &mut self,
        _reason: UpgradeBlockReason,
        _detail: &str,
    ) -> UpgradeResolution {
        UpgradeResolution::Abort
    }
}

/// Error returned by install or uninstall operations.
#[derive(Debug)]
pub struct EngineError {
    message: String,
}

impl EngineError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for EngineError {}

/// Returns the canonical per-user default installation directory for the current OS.
#[must_use]
pub fn default_install_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA")
            && !local.is_empty()
        {
            return PathBuf::from(local).join("Programs").join("Runvil");
        }
        user_home_dir()
            .join("AppData")
            .join("Local")
            .join("Programs")
            .join("Runvil")
    }
    #[cfg(target_os = "macos")]
    {
        user_home_dir().join("Applications").join("Runvil")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        user_home_dir().join(".local").join("share").join("runvil")
    }
}

/// Returns the user's home directory from OS environment variables.
#[must_use]
pub fn user_home_dir() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE")
            .filter(|value| !value.is_empty())
            .map_or_else(|| PathBuf::from("C:\\"), PathBuf::from)
    }
    #[cfg(unix)]
    {
        std::env::var_os("HOME")
            .filter(|value| !value.is_empty())
            .map_or_else(|| PathBuf::from("/"), PathBuf::from)
    }
}

/// Returns available free disk space in bytes for `path` (walking up to the
/// nearest existing ancestor directory).
#[must_use]
pub fn available_disk_bytes(path: &Path) -> Option<u64> {
    let mut probe = Some(path);
    while let Some(current) = probe {
        if current.exists() {
            return fs4::available_space(current).ok();
        }
        probe = current.parent();
    }
    None
}

/// Resolves component dependencies, ensuring [`ComponentId::Agent`] is included
/// whenever any dependent component is selected, and returns components in
/// canonical order filtered to `available`.
#[must_use]
pub fn resolve_components(
    requested: &[ComponentId],
    available: &[ComponentId],
) -> Vec<ComponentId> {
    let available_set: BTreeSet<ComponentId> = available.iter().copied().collect();
    let mut selected: BTreeSet<ComponentId> = requested
        .iter()
        .copied()
        .filter(|id| available_set.contains(id))
        .collect();
    if selected.iter().any(|id| id.requires_agent()) && available_set.contains(&ComponentId::Agent)
    {
        selected.insert(ComponentId::Agent);
    }
    ComponentId::all_ordered()
        .into_iter()
        .filter(|id| selected.contains(id))
        .collect()
}

/// Reads `<target_dir>/install-manifest.json` if present.
///
/// # Errors
///
/// Returns an error if the manifest does not exist or cannot be parsed.
pub fn read_installed_manifest(target_dir: &Path) -> Result<InstalledManifest, EngineError> {
    let path = target_dir.join(INSTALL_MANIFEST_FILE);
    let raw = fs::read_to_string(&path)
        .map_err(|error| EngineError::new(format!("cannot read {}: {error}", path.display())))?;
    serde_json::from_str(&raw)
        .map_err(|error| EngineError::new(format!("invalid {}: {error}", path.display())))
}

/// Launches `<target_dir>/bin/runvil auth` detached so the installer can exit cleanly.
///
/// # Errors
///
/// Returns an error if the `runvil` binary is missing or cannot be spawned.
pub fn launch_runvil_auth(target_dir: &Path) -> Result<(), EngineError> {
    let bin_name = if cfg!(windows) {
        "runvil.exe"
    } else {
        "runvil"
    };
    let exe = target_dir.join("bin").join(bin_name);
    if !exe.is_file() {
        return Err(EngineError::new(format!(
            "cannot launch runvil auth: {} not found",
            exe.display()
        )));
    }
    let mut command = std::process::Command::new(&exe);
    command.arg("auth");
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        command.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS);
    }
    command.spawn().map_err(|error| {
        EngineError::new(format!("failed to start {} auth: {error}", exe.display()))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests;
