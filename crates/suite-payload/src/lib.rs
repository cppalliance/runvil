//! Offline self-extracting payload format (`RVSUITE1`) for Runvil Suite.
//!
//! A payload block holds one gzip-compressed tar archive per selectable
//! component, followed by a JSON [`PayloadManifest`] and a fixed 64-byte EOF
//! trailer. The same payload format works both as a standalone file
//! (`Contents/Resources/payload.rvsuite` on macOS or a sibling file during
//! local testing) and appended directly to a Windows or Linux installer stub.

mod format;
mod reader;
mod writer;

use std::fmt;

use serde::{Deserialize, Serialize};

pub use reader::{
    ExtractedComponent, PayloadReader, PayloadSource, copy_stub_without_payload,
    find_enclosing_macos_app, open_embedded, open_file,
};
pub use writer::{ComponentInput, PayloadMetadata, append_payload_to_stub, write_payload_file};

/// Selectable Runvil Suite components packaged into an offline installer.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub enum ComponentId {
    /// Core CLI (`runvil`, `terminal-sandbox`, and optional ONNX Runtime).
    #[serde(rename = "com.runvil.agent")]
    Agent,
    /// Background MCP daemon auto-start registration.
    #[serde(rename = "com.runvil.agent.service")]
    AgentService,
    /// Runvil Assistant desktop chat workspace.
    #[serde(rename = "com.runvil.assistant")]
    Assistant,
    /// Runvil Workshop desktop IDE.
    #[serde(rename = "com.runvil.workshop")]
    Workshop,
    /// TeachPad interactive teaching app.
    #[serde(rename = "com.runvil.teachpad")]
    TeachPad,
}

impl ComponentId {
    /// Canonical package identifier string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "com.runvil.agent",
            Self::AgentService => "com.runvil.agent.service",
            Self::Assistant => "com.runvil.assistant",
            Self::Workshop => "com.runvil.workshop",
            Self::TeachPad => "com.runvil.teachpad",
        }
    }

    /// Parses a package identifier or short CLI alias (for example `agent`,
    /// `service`, `assistant`, `workshop`, `teachpad`).
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "com.runvil.agent" | "agent" => Some(Self::Agent),
            "com.runvil.agent.service" | "service" => Some(Self::AgentService),
            "com.runvil.assistant" | "assistant" => Some(Self::Assistant),
            "com.runvil.workshop" | "workshop" => Some(Self::Workshop),
            "com.runvil.teachpad" | "teachpad" => Some(Self::TeachPad),
            _ => None,
        }
    }

    /// Human-readable display name shown in the installer UI.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Agent => "Runvil Agent CLI",
            Self::AgentService => "Background Service",
            Self::Assistant => "Runvil Assistant",
            Self::Workshop => "Runvil Workshop",
            Self::TeachPad => "TeachPad",
        }
    }

    /// Short description shown in the installer UI.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Agent => "Core runtime, MCP server, credentials console, and SQLite replay.",
            Self::AgentService => {
                "Keeps the local MCP daemon warm at login for editors and scripts."
            }
            Self::Assistant => "Thread-first desktop chat assistant with durable journals.",
            Self::Workshop => "Desktop IDE with prompt editor, file explorer, and chat panel.",
            Self::TeachPad => "Interactive desktop teaching app with living lesson packs.",
        }
    }

    /// Whether selecting this component requires [`ComponentId::Agent`].
    #[must_use]
    pub const fn requires_agent(self) -> bool {
        !matches!(self, Self::Agent)
    }

    /// Canonical display order used in the installer UI.
    #[must_use]
    pub const fn all_ordered() -> [Self; 5] {
        [
            Self::Agent,
            Self::AgentService,
            Self::Assistant,
            Self::Workshop,
            Self::TeachPad,
        ]
    }
}

/// Target platform recorded in a payload manifest.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TargetPlatform {
    /// Windows x64.
    Windows,
    /// macOS Apple Silicon (ARM64).
    MacosArm,
    /// macOS Intel (x64).
    MacosIntel,
    /// Linux x64.
    Linux,
    /// Linux ARM64.
    LinuxArm,
}

impl TargetPlatform {
    /// Parses a CLI platform slug.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "windows" => Some(Self::Windows),
            "macos-arm" => Some(Self::MacosArm),
            "macos-intel" => Some(Self::MacosIntel),
            "linux" => Some(Self::Linux),
            "linux-arm" => Some(Self::LinuxArm),
            _ => None,
        }
    }

    /// Human-readable target label shown on the Welcome banner.
    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Windows => "Windows x64 \u{00b7} Per-user install",
            Self::MacosArm => "macOS Apple Silicon \u{00b7} Per-user install",
            Self::MacosIntel => "macOS Intel \u{00b7} Per-user install",
            Self::Linux => "Linux x64 \u{00b7} Per-user install",
            Self::LinuxArm => "Linux ARM64 \u{00b7} Per-user install",
        }
    }

    /// Operating system key consumed by the WebView UI (`windows`, `macos`, `linux`).
    #[must_use]
    pub const fn ui_os_key(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::MacosArm | Self::MacosIntel => "macos",
            Self::Linux | Self::LinuxArm => "linux",
        }
    }
}

/// Metadata for one component slice inside a payload file.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ComponentArchive {
    /// Component identifier.
    pub id: ComponentId,
    /// Uncompressed size on disk in bytes.
    pub installed_bytes: u64,
    /// Byte offset of this component's compressed tar slice relative to `payload_offset`.
    pub archive_offset: u64,
    /// Length of this component's compressed tar slice in bytes (`0` for metadata-only components).
    pub archive_len: u64,
    /// Lowercase hexadecimal SHA-256 of the compressed tar slice (empty when `archive_len == 0`).
    pub archive_sha256: String,
    /// Number of regular files and symlinks inside this component archive.
    pub file_count: u64,
}

/// Manifest embedded at the end of every Runvil Suite offline payload.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PayloadManifest {
    /// Format schema version (currently `1`).
    pub format_version: u32,
    /// Suite release version string (for example `0.3.1`).
    pub version: String,
    /// Whether this installer was built as a nightly prerelease.
    pub nightly: bool,
    /// Platform this payload was built for.
    pub platform: TargetPlatform,
    /// Components available in this payload, in UI display order.
    pub components: Vec<ComponentArchive>,
}

impl PayloadManifest {
    /// Looks up a component entry by identifier.
    #[must_use]
    pub fn component(&self, id: ComponentId) -> Option<&ComponentArchive> {
        self.components.iter().find(|entry| entry.id == id)
    }

    /// Installer title shown in window chrome and OS registration.
    #[must_use]
    pub fn title(&self) -> String {
        if self.nightly {
            "Runvil Suite Nightly".to_owned()
        } else {
            format!("Runvil Suite {}", self.version)
        }
    }
}

/// Errors produced when packing, locating, verifying, or extracting a payload.
#[derive(Debug)]
pub struct PayloadError {
    message: String,
}

impl PayloadError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for PayloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PayloadError {}

#[cfg(test)]
mod tests;
