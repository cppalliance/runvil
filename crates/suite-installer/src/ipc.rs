//! Typed JSON IPC protocol between the embedded WebView UI and Rust.

use serde::{Deserialize, Serialize};
use suite_engine::{EngineEvent, UpgradeBlockReason};

const ALLOWED_EXTERNAL_URLS: [&str; 3] = [
    "https://unsloth.ai/",
    "https://runvil.org",
    "https://github.com/cppalliance/runvil",
];

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase")]
pub(crate) enum UiCommand {
    Ready,
    Painted,
    BrowseFolder {
        #[serde(rename = "currentDir")]
        current_dir: String,
    },
    OpenExternal {
        url: String,
    },
    StartInstall {
        #[serde(rename = "targetDir")]
        target_dir: String,
        components: Vec<String>,
    },
    UpgradeDecision {
        action: String,
    },
    FinishInstall {
        #[serde(rename = "launchAuth")]
        launch_auth: bool,
        #[serde(rename = "targetDir")]
        target_dir: String,
    },
    StartUninstall {
        #[serde(rename = "targetDir")]
        target_dir: String,
    },
    FinishUninstall {
        #[serde(rename = "targetDir")]
        target_dir: String,
    },
    DragWindow,
    Minimize,
    Close,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ComponentSummary {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) installed_bytes: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InstalledSummary {
    pub(crate) version: String,
    pub(crate) install_dir: String,
    pub(crate) installed_bytes: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InitPayload {
    pub(crate) mode: &'static str,
    pub(crate) os: &'static str,
    pub(crate) version: String,
    pub(crate) title: String,
    pub(crate) target_label: String,
    pub(crate) target_dir: String,
    pub(crate) free_bytes: Option<u64>,
    pub(crate) components: Vec<ComponentSummary>,
    pub(crate) installed_manifest: Option<InstalledSummary>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum UiEvent {
    Init(InitPayload),
    FolderSelected {
        path: String,
        #[serde(rename = "freeBytes")]
        free_bytes: Option<u64>,
    },
    Step {
        index: usize,
        status: &'static str,
        title: String,
        detail: String,
        percent: u8,
    },
    Log {
        line: String,
    },
    #[serde(rename = "upgrade-blocked")]
    UpgradeBlocked {
        reason: UpgradeBlockReason,
        detail: String,
    },
    InstallDone {
        #[serde(rename = "targetDir")]
        target_dir: String,
    },
    UninstallDone {
        #[serde(rename = "targetDir")]
        target_dir: String,
    },
    Error {
        message: String,
    },
}

impl From<EngineEvent> for UiEvent {
    fn from(event: EngineEvent) -> Self {
        match event {
            EngineEvent::Step {
                index,
                status,
                title,
                detail,
                percent,
            } => Self::Step {
                index,
                status,
                title,
                detail,
                percent,
            },
            EngineEvent::Log { line } => Self::Log { line },
            EngineEvent::UpgradeBlocked { reason, detail } => {
                Self::UpgradeBlocked { reason, detail }
            }
        }
    }
}

pub(crate) fn open_allowed_url(url: &str) {
    if ALLOWED_EXTERNAL_URLS.contains(&url) {
        let _ = open::that_detached(url);
    }
}
