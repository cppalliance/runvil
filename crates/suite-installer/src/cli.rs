//! CLI parsing and headless `--silent` install/uninstall entry points.

use std::path::{Path, PathBuf};

use suite_engine::{
    InstallRequest, SilentProgressSink, SystemCommandRunner, UninstallRequest, default_install_dir,
    install, uninstall,
};
use suite_payload::{ComponentId, open_embedded};

pub(crate) const USAGE: &str = "\
Runvil Suite offline installer and uninstaller.

USAGE:
    runvil-suite-installer                              Launch graphical installer
    runvil-suite-installer --uninstall [--root <DIR>]   Launch graphical uninstaller
    runvil-suite-installer --silent install [OPTIONS]   Unattended install
    runvil-suite-installer --silent uninstall [OPTIONS] Unattended uninstall

OPTIONS:
    --root <DIR>              Install or uninstall root directory
    --components <CSV>        Comma-separated components (agent,service,assistant,workshop,teachpad)
    --accept-licenses         Confirm acceptance of the Boost Software License 1.0
    --no-path                 Skip modifying user PATH (for isolated testing)
    --no-register             Skip creating OS shortcuts / Uninstall registry entries
    --version                 Print installer version
    -h, --help                Print this help
";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum LaunchAction {
    Help,
    Version,
    GuiInstall {
        root: Option<PathBuf>,
    },
    GuiUninstall {
        root: Option<PathBuf>,
    },
    SilentInstall {
        root: PathBuf,
        components: Option<Vec<ComponentId>>,
        accept_licenses: bool,
        skip_path: bool,
        skip_register: bool,
    },
    SilentUninstall {
        root: PathBuf,
        skip_path: bool,
        skip_register: bool,
    },
}

/// Returns true when the executable name indicates an installed uninstaller stub.
pub(crate) fn is_uninstall_exe_name(exe_path: &Path) -> bool {
    exe_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .is_some_and(|stem| stem.to_ascii_lowercase().starts_with("uninstall"))
}

/// Infers the installation root for an installed uninstaller stub if no `--root` was passed.
pub(crate) fn infer_uninstall_root(exe_path: &Path) -> PathBuf {
    if let Some(app_root) = suite_payload::find_enclosing_macos_app(exe_path)
        && let Some(parent) = app_root.parent()
        && parent.join(suite_engine::INSTALL_MANIFEST_FILE).is_file()
    {
        return parent.to_path_buf();
    }
    if let Some(parent) = exe_path.parent()
        && parent.join(suite_engine::INSTALL_MANIFEST_FILE).is_file()
    {
        return parent.to_path_buf();
    }
    default_install_dir()
}

pub(crate) fn parse_args(args: &[String], exe_path: &Path) -> Result<LaunchAction, String> {
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        return Ok(LaunchAction::Help);
    }
    if args.iter().any(|arg| arg == "--version") {
        return Ok(LaunchAction::Version);
    }

    let mut silent = false;
    let mut uninstall_flag = false;
    let mut command: Option<String> = None;
    let mut root: Option<PathBuf> = None;
    let mut components: Option<Vec<ComponentId>> = None;
    let mut accept_licenses = false;
    let mut skip_path = false;
    let mut skip_register = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--silent" => silent = true,
            "--uninstall" => uninstall_flag = true,
            "--accept-licenses" => accept_licenses = true,
            "--no-path" => skip_path = true,
            "--no-register" => skip_register = true,
            "--root" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| "--root requires a directory".to_owned())?;
                root = Some(PathBuf::from(value));
            }
            "--components" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| "--components requires a comma-separated list".to_owned())?;
                components = Some(parse_components_csv(value)?);
            }
            "install" | "uninstall" if command.is_none() => {
                command = Some(args[i].clone());
            }
            other => {
                return Err(format!("unsupported argument `{other}`\n\n{USAGE}"));
            }
        }
        i += 1;
    }

    let default_uninstall = uninstall_flag || is_uninstall_exe_name(exe_path);
    if silent {
        let is_un = match command.as_deref() {
            Some("uninstall") => true,
            Some("install") => false,
            None => default_uninstall,
            _ => unreachable!(),
        };
        if is_un {
            let target = root.unwrap_or_else(|| infer_uninstall_root(exe_path));
            return Ok(LaunchAction::SilentUninstall {
                root: target,
                skip_path,
                skip_register,
            });
        }
        return Ok(LaunchAction::SilentInstall {
            root: root.unwrap_or_else(default_install_dir),
            components,
            accept_licenses,
            skip_path,
            skip_register,
        });
    }

    if default_uninstall || command.as_deref() == Some("uninstall") {
        Ok(LaunchAction::GuiUninstall { root })
    } else {
        Ok(LaunchAction::GuiInstall { root })
    }
}

fn parse_components_csv(csv: &str) -> Result<Vec<ComponentId>, String> {
    let mut out = Vec::new();
    for raw in csv.split(',').filter(|part| !part.trim().is_empty()) {
        let id = ComponentId::parse(raw).ok_or_else(|| {
            format!(
                "unknown component `{raw}` (expected agent, service, assistant, workshop, or teachpad)"
            )
        })?;
        out.push(id);
    }
    if out.is_empty() {
        return Err("--components must name at least one component".to_owned());
    }
    Ok(out)
}

pub(crate) fn run_silent_install(
    exe_path: &Path,
    root: PathBuf,
    components: Option<Vec<ComponentId>>,
    accept_licenses: bool,
    skip_path: bool,
    skip_register: bool,
) -> Result<(), String> {
    if !accept_licenses {
        return Err("silent install requires --accept-licenses".to_owned());
    }
    let reader = open_embedded(exe_path).map_err(|error| error.to_string())?;
    let selected = components.unwrap_or_else(|| {
        reader
            .manifest()
            .components
            .iter()
            .map(|entry| entry.id)
            .collect()
    });
    let skip_service = std::env::var("RUNVIL_SKIP_SERVICE_INSTALL").as_deref() == Ok("1");
    let request = InstallRequest {
        target_dir: root,
        components: selected,
        current_exe: exe_path.to_path_buf(),
        skip_path_update: skip_path,
        skip_os_registration: skip_register,
        skip_service_install: skip_service,
    };
    let mut runner = SystemCommandRunner;
    let mut sink = SilentProgressSink;
    install(&reader, &request, &mut runner, &mut sink).map_err(|error| error.to_string())?;
    Ok(())
}

pub(crate) fn run_silent_uninstall(
    exe_path: &Path,
    root: &Path,
    skip_path: bool,
    skip_register: bool,
) -> Result<(), String> {
    let request = UninstallRequest {
        target_dir: root.to_path_buf(),
        current_exe: exe_path.to_path_buf(),
        skip_path_update: skip_path,
        skip_os_registration: skip_register,
    };
    let mut runner = SystemCommandRunner;
    let mut sink = SilentProgressSink;
    uninstall(&request, &mut runner, &mut sink).map_err(|error| error.to_string())?;
    suite_engine::schedule_self_delete(root, exe_path);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use suite_payload::ComponentId;

    use super::{LaunchAction, is_uninstall_exe_name, parse_args};

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parses_silent_install_and_uninstall_flags() {
        let exe = Path::new("/tmp/Runvil-Suite_x64-setup.run");
        let parsed = parse_args(
            &strings(&[
                "--silent",
                "install",
                "--accept-licenses",
                "--root",
                "/tmp/out",
                "--components",
                "agent,workshop",
            ]),
            exe,
        )
        .expect("parse");
        assert_eq!(
            parsed,
            LaunchAction::SilentInstall {
                root: "/tmp/out".into(),
                components: Some(vec![ComponentId::Agent, ComponentId::Workshop]),
                accept_licenses: true,
                skip_path: false,
                skip_register: false,
            }
        );

        let un_exe = Path::new("/tmp/out/uninstall.exe");
        assert!(is_uninstall_exe_name(un_exe));
        let un = parse_args(&strings(&["--silent"]), un_exe).expect("parse uninstall");
        assert!(matches!(un, LaunchAction::SilentUninstall { .. }));
    }
}
