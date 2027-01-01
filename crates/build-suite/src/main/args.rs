//! Command-line parsing and platform metadata for `cargo suite`.

use std::path::PathBuf;

pub(crate) const USAGE: &str = "\
Build one platform's offline Runvil Suite installer using Qt IFW 4.11.1.

USAGE:
    cargo suite --platform <PLATFORM> --version <VER> [--nightly] \\
        --assets <DIR> --icons-dir <DIR> --output-dir <DIR> [--qtifw-dir <DIR>]

PLATFORMS:
    windows, macos-arm, macos-intel, linux, linux-arm

OPTIONS:
    --platform <PLATFORM>  Target platform for the installer
    --version <VER>        Suite version string (for example, 0.3.1)
    --nightly              Build with nightly naming and title
    --assets <DIR>         Directory holding prebuilt component assets
    --icons-dir <DIR>      Directory holding icon.png (plus icon.ico / icon.icns)
    --output-dir <DIR>     Directory where the final installer is written
    --qtifw-dir <DIR>      Qt IFW 4.11.1 directory holding bin/ (overrides QTIFWDIR)
    -h, --help             Print this help
";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Platform {
    Windows,
    MacOsArm,
    MacOsIntel,
    Linux,
    LinuxArm,
}

impl Platform {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "windows" => Some(Self::Windows),
            "macos-arm" => Some(Self::MacOsArm),
            "macos-intel" => Some(Self::MacOsIntel),
            "linux" => Some(Self::Linux),
            "linux-arm" => Some(Self::LinuxArm),
            _ => None,
        }
    }

    pub(crate) fn is_windows(self) -> bool {
        matches!(self, Self::Windows)
    }

    pub(crate) fn is_macos(self) -> bool {
        matches!(self, Self::MacOsArm | Self::MacOsIntel)
    }

    pub(crate) fn target_dir(self) -> &'static str {
        match self {
            Self::Windows => "@HomeDir@/AppData/Local/Programs/Runvil",
            Self::MacOsArm | Self::MacOsIntel => "@HomeDir@/Applications/Runvil",
            Self::Linux | Self::LinuxArm => "@HomeDir@/.local/share/runvil",
        }
    }

    pub(crate) fn installer_filename(self, nightly: bool) -> String {
        let prefix = if nightly {
            "Runvil-Suite-Nightly"
        } else {
            "Runvil-Suite"
        };
        let suffix = match self {
            Self::Windows => "x64-setup.exe",
            Self::MacOsArm => "aarch64-setup.dmg",
            Self::MacOsIntel => "x64-setup.dmg",
            Self::Linux => "amd64-setup.run",
            Self::LinuxArm => "aarch64-setup.run",
        };
        format!("{prefix}_{suffix}")
    }

    pub(crate) fn agent_archive_name(self) -> &'static str {
        match self {
            Self::Windows => "runvil-x86_64-pc-windows-msvc.zip",
            Self::MacOsArm => "runvil-aarch64-apple-darwin.tar.gz",
            Self::MacOsIntel => "runvil-x86_64-apple-darwin.tar.gz",
            Self::Linux => "runvil-x86_64-unknown-linux-gnu.tar.gz",
            Self::LinuxArm => "runvil-aarch64-unknown-linux-gnu.tar.gz",
        }
    }

    pub(crate) fn arch_tag(self) -> &'static str {
        match self {
            Self::Windows | Self::MacOsIntel => "x64",
            Self::MacOsArm | Self::LinuxArm => "aarch64",
            Self::Linux => "amd64",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SuiteRequest {
    pub(crate) platform: Platform,
    pub(crate) version: String,
    pub(crate) nightly: bool,
    pub(crate) assets: PathBuf,
    pub(crate) icons_dir: PathBuf,
    pub(crate) output_dir: PathBuf,
    pub(crate) qtifw_dir: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Flag {
    Platform,
    Version,
    Nightly,
    Assets,
    IconsDir,
    OutputDir,
    QtIfwDir,
}

impl Flag {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "--platform" => Some(Self::Platform),
            "--version" => Some(Self::Version),
            "--nightly" => Some(Self::Nightly),
            "--assets" => Some(Self::Assets),
            "--icons-dir" => Some(Self::IconsDir),
            "--output-dir" => Some(Self::OutputDir),
            "--qtifw-dir" => Some(Self::QtIfwDir),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
struct RawOptions {
    platform: Option<Platform>,
    version: Option<String>,
    nightly: bool,
    assets: Option<PathBuf>,
    icons_dir: Option<PathBuf>,
    output_dir: Option<PathBuf>,
    qtifw_dir: Option<PathBuf>,
}

impl RawOptions {
    fn seen(&self, flag: Flag) -> bool {
        match flag {
            Flag::Platform => self.platform.is_some(),
            Flag::Version => self.version.is_some(),
            Flag::Nightly => self.nightly,
            Flag::Assets => self.assets.is_some(),
            Flag::IconsDir => self.icons_dir.is_some(),
            Flag::OutputDir => self.output_dir.is_some(),
            Flag::QtIfwDir => self.qtifw_dir.is_some(),
        }
    }

    fn apply(
        &mut self,
        flag: Flag,
        args: &[String],
        index: &mut usize,
    ) -> Result<(), anyhow::Error> {
        match flag {
            Flag::Nightly => self.nightly = true,
            Flag::Platform => {
                let value = value_after(args, *index, "a platform name")?;
                let platform = Platform::parse(value).ok_or_else(|| {
                    usage_error(&format!(
                        "unsupported platform `{value}` (expected windows, macos-arm, \
                         macos-intel, linux, or linux-arm)"
                    ))
                })?;
                self.platform = Some(platform);
                *index += 1;
            }
            Flag::Version => {
                let value = value_after(args, *index, "a version string")?;
                if !is_valid_version(value) {
                    return Err(usage_error(&format!(
                        "argument `--version` needs a valid version string, got `{value}`"
                    )));
                }
                self.version = Some(value.to_owned());
                *index += 1;
            }
            Flag::Assets => {
                self.assets = Some(PathBuf::from(value_after(args, *index, "a directory")?));
                *index += 1;
            }
            Flag::IconsDir => {
                self.icons_dir = Some(PathBuf::from(value_after(args, *index, "a directory")?));
                *index += 1;
            }
            Flag::OutputDir => {
                self.output_dir = Some(PathBuf::from(value_after(args, *index, "a directory")?));
                *index += 1;
            }
            Flag::QtIfwDir => {
                self.qtifw_dir = Some(PathBuf::from(value_after(args, *index, "a directory")?));
                *index += 1;
            }
        }
        Ok(())
    }
}

pub(crate) fn parse_arguments(args: &[String]) -> Result<SuiteRequest, anyhow::Error> {
    let mut raw = RawOptions::default();
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].as_str();
        let flag = Flag::parse(argument)
            .ok_or_else(|| usage_error(&format!("unsupported argument `{argument}`")))?;
        if raw.seen(flag) {
            return Err(usage_error(&format!("duplicate argument `{argument}`")));
        }
        raw.apply(flag, args, &mut index)?;
        index += 1;
    }
    Ok(SuiteRequest {
        platform: raw
            .platform
            .ok_or_else(|| usage_error("missing required argument `--platform <PLATFORM>`"))?,
        version: raw
            .version
            .ok_or_else(|| usage_error("missing required argument `--version <VER>`"))?,
        nightly: raw.nightly,
        assets: raw
            .assets
            .ok_or_else(|| usage_error("missing required argument `--assets <DIR>`"))?,
        icons_dir: raw
            .icons_dir
            .ok_or_else(|| usage_error("missing required argument `--icons-dir <DIR>`"))?,
        output_dir: raw
            .output_dir
            .ok_or_else(|| usage_error("missing required argument `--output-dir <DIR>`"))?,
        qtifw_dir: raw.qtifw_dir,
    })
}

fn value_after<'a>(
    args: &'a [String],
    index: usize,
    expected: &str,
) -> Result<&'a str, anyhow::Error> {
    let name = &args[index];
    match args.get(index + 1) {
        Some(value) if !value.is_empty() && !value.starts_with('-') => Ok(value),
        _ => Err(usage_error(&format!("argument `{name}` needs {expected}"))),
    }
}

fn is_valid_version(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_digit()
        && chars.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_')
        })
}

fn usage_error(message: &str) -> anyhow::Error {
    anyhow::anyhow!("{message}\n\n{USAGE}")
}
