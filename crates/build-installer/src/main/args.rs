//! Command-line parsing for the installer and manifest modes.

use std::path::PathBuf;

pub(super) const USAGE: &str = "\
Build one platform's Runvil installer, or write a release's latest.json and
SHA256SUMS. The installer is built from the runvil-workshop checkout the
RUNVIL_WORKSHOP environment variable names: `cargo workshop bundle` runs
there and builds Workshop's Tauri bundle in release. For Windows targets
that bundle is the installer, the NSIS setup. macOS and Linux installers
install Workshop and need Qt IFW 4.11.1, found through QTIFWDIR (the
directory holding bin/) or else binarycreator on PATH.

The checkout's workspace version and toolchain channel must equal this
workspace's.

USAGE:
    cargo installer [--target <triple>] [--sign]
    cargo installer manifest --assets <dir> --base-url <url> [--public-key <file>]

OPTIONS:
    --target <triple>   Build for this target triple instead of the host
    --sign              Sign the updater files with TAURI_SIGNING_PRIVATE_KEY
                        and TAURI_SIGNING_PRIVATE_KEY_PASSWORD (unset is empty)
    --assets <dir>      The directory holding every platform's published
                        files, exactly one release's; latest.json and
                        SHA256SUMS are written into it
    --base-url <url>    The URL the release's files are downloaded from
    --public-key <file> The updater public key to verify against, instead
                        of plugins.updater.pubkey in the Workshop checkout's
                        tauri.conf.json
    -h, --help          Print this help
";

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Request {
    Installer(InstallerRequest),
    Manifest(ManifestRequest),
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct InstallerRequest {
    pub(super) target: Option<String>,
    pub(super) sign: bool,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct ManifestRequest {
    pub(super) assets: PathBuf,
    pub(super) base_url: String,
    pub(super) public_key: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Flag {
    Target,
    Sign,
    Assets,
    BaseUrl,
    PublicKey,
}

impl Flag {
    const ALL: [Self; 5] = [
        Self::Target,
        Self::Sign,
        Self::Assets,
        Self::BaseUrl,
        Self::PublicKey,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Target => "--target",
            Self::Sign => "--sign",
            Self::Assets => "--assets",
            Self::BaseUrl => "--base-url",
            Self::PublicKey => "--public-key",
        }
    }
}

#[derive(Debug, Default)]
struct Options {
    target: Option<String>,
    sign: bool,
    assets: Option<String>,
    base_url: Option<String>,
    public_key: Option<String>,
}

impl Options {
    fn parse(args: &[String], allowed: &[Flag]) -> Result<Self, anyhow::Error> {
        let mut options = Self::default();
        let mut index = 0;
        while index < args.len() {
            let argument = args[index].as_str();
            let flag = Flag::ALL
                .into_iter()
                .find(|flag| flag.name() == argument && allowed.contains(flag))
                .ok_or_else(|| usage_error(&format!("unsupported argument `{argument}`")))?;
            if options.seen(flag) {
                return Err(usage_error(&format!("duplicate argument `{argument}`")));
            }
            match flag {
                Flag::Sign => options.sign = true,
                Flag::Target => {
                    let value = value_after(args, index, "a target triple")?;
                    if !valid_target_triple(value) {
                        return Err(usage_error(&format!(
                            "argument `--target` needs a valid target triple, got `{value}`"
                        )));
                    }
                    options.target = Some(value.to_owned());
                    index += 1;
                }
                Flag::Assets => {
                    options.assets = Some(value_after(args, index, "a directory")?.to_owned());
                    index += 1;
                }
                Flag::BaseUrl => {
                    options.base_url = Some(value_after(args, index, "a URL")?.to_owned());
                    index += 1;
                }
                Flag::PublicKey => {
                    options.public_key = Some(value_after(args, index, "a path")?.to_owned());
                    index += 1;
                }
            }
            index += 1;
        }
        Ok(options)
    }

    fn seen(&self, flag: Flag) -> bool {
        match flag {
            Flag::Target => self.target.is_some(),
            Flag::Sign => self.sign,
            Flag::Assets => self.assets.is_some(),
            Flag::BaseUrl => self.base_url.is_some(),
            Flag::PublicKey => self.public_key.is_some(),
        }
    }
}

pub(super) fn parse_arguments(args: &[String]) -> Result<Request, anyhow::Error> {
    if let Some((mode, rest)) = args.split_first()
        && mode == "manifest"
    {
        return parse_manifest(rest);
    }
    if args.iter().any(|argument| argument == "--release") {
        return Err(usage_error(
            "`cargo installer` always builds the release profile; drop `--release`",
        ));
    }
    let options = Options::parse(args, &[Flag::Target, Flag::Sign])?;
    Ok(Request::Installer(InstallerRequest {
        target: options.target,
        sign: options.sign,
    }))
}

fn parse_manifest(args: &[String]) -> Result<Request, anyhow::Error> {
    let options = Options::parse(args, &[Flag::Assets, Flag::BaseUrl, Flag::PublicKey])?;
    let assets = options
        .assets
        .ok_or_else(|| usage_error("`manifest` needs `--assets <dir>`"))?;
    let base_url = options
        .base_url
        .ok_or_else(|| usage_error("`manifest` needs `--base-url <url>`"))?;
    Ok(Request::Manifest(ManifestRequest {
        assets: PathBuf::from(assets),
        base_url,
        public_key: options.public_key.map(PathBuf::from),
    }))
}

fn value_after<'a>(
    args: &'a [String],
    index: usize,
    expected: &str,
) -> Result<&'a str, anyhow::Error> {
    let name = &args[index];
    match args.get(index + 1) {
        Some(value) if !value.starts_with('-') => Ok(value),
        _ => Err(usage_error(&format!("argument `{name}` needs {expected}"))),
    }
}

fn usage_error(message: &str) -> anyhow::Error {
    anyhow::anyhow!("{message}\n\n{USAGE}")
}

pub(super) fn valid_target_triple(target: &str) -> bool {
    let parts: Vec<&str> = target.split('-').collect();
    parts.len() >= 3
        && parts.iter().all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '_')
        })
}
