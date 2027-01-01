//! OS launcher creation, Windows Uninstall registry entries, and uninstaller stub setup.

#[cfg(any(target_os = "macos", windows))]
use std::ffi::OsString;
#[cfg(any(all(unix, not(target_os = "macos")), test))]
use std::fs;
use std::path::{Path, PathBuf};

use suite_payload::{ComponentId, PayloadManifest, PayloadSource, copy_stub_without_payload};

use crate::{CommandRunner, EngineError};

#[cfg(windows)]
const UNINSTALL_REG_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\RunvilSuite";

/// Creates OS launchers (Windows Start Menu `.lnk` or Linux XDG `.desktop`) for
/// the selected desktop components and returns their absolute paths for the
/// uninstall manifest.
#[cfg_attr(
    target_os = "macos",
    expect(
        clippy::unnecessary_wraps,
        reason = "Windows and Linux launcher creation can fail"
    )
)]
pub(crate) fn create_launchers(
    target_dir: &Path,
    components: &[ComponentId],
    runner: &mut impl CommandRunner,
) -> Result<Vec<String>, EngineError> {
    #[cfg(windows)]
    {
        create_windows_shortcuts(target_dir, components, runner)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = runner;
        let xdg_data = std::env::var_os("XDG_DATA_HOME")
            .filter(|value| !value.is_empty())
            .map_or_else(
                || crate::user_home_dir().join(".local").join("share"),
                PathBuf::from,
            );
        create_linux_desktop_entries(target_dir, &xdg_data.join("applications"), components)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (target_dir, components, runner);
        Ok(Vec::new())
    }
}

/// Removes previously recorded launcher files and empty parent shortcut folders,
/// returning any launcher paths that could not be deleted.
pub(crate) fn remove_launchers(launchers: &[String]) -> Vec<String> {
    let mut remaining = Vec::new();
    for item in launchers {
        let path = PathBuf::from(item);
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => {
                remaining.push(item.clone());
                continue;
            }
        }
        if let Some(parent) = path.parent()
            && parent.file_name().is_some_and(|name| name == "Runvil")
        {
            let _ = std::fs::remove_dir(parent);
        }
    }
    remaining
}

/// Installs the payload-free uninstaller stub into `target_dir` and returns its
/// relative path within `target_dir`.
pub(crate) fn install_uninstaller_stub(
    current_exe: &Path,
    source: &PayloadSource,
    target_dir: &Path,
    runner: &mut impl CommandRunner,
) -> Result<String, EngineError> {
    #[cfg(target_os = "macos")]
    {
        install_macos_uninstaller_app(current_exe, source, target_dir, runner)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = runner;
        let rel = if cfg!(windows) {
            "uninstall.exe"
        } else {
            "uninstall"
        };
        let dst = target_dir.join(rel);
        copy_stub_without_payload(current_exe, source, &dst).map_err(|error| {
            EngineError::new(format!("cannot install uninstaller stub: {error}"))
        })?;
        Ok(rel.to_owned())
    }
}

/// Registers the Windows Add/Remove Programs Uninstall entry (no-op on Unix).
#[cfg_attr(
    not(windows),
    expect(
        clippy::unnecessary_wraps,
        reason = "Windows registry registration can fail"
    )
)]
pub(crate) fn register_windows_uninstall(
    target_dir: &Path,
    manifest: &PayloadManifest,
    uninstaller_rel: &str,
    installed_bytes: u64,
) -> Result<(), EngineError> {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey(UNINSTALL_REG_KEY).map_err(|error| {
            EngineError::new(format!("cannot create Uninstall registry key: {error}"))
        })?;
        let uninstaller = target_dir.join(uninstaller_rel);
        let uninstaller_str = uninstaller.to_string_lossy().replace('/', "\\");
        let target_str = target_dir.to_string_lossy().replace('/', "\\");
        let size_kb = u32::try_from(installed_bytes / 1024).unwrap_or(u32::MAX);

        let pairs = [
            ("DisplayName", manifest.title()),
            ("DisplayVersion", manifest.version.clone()),
            ("Publisher", "The C++ Alliance, Inc.".to_owned()),
            ("URLInfoAbout", "https://runvil.org".to_owned()),
            ("DisplayIcon", format!("{uninstaller_str},0")),
            ("InstallLocation", target_str),
            (
                "UninstallString",
                format!("\"{uninstaller_str}\" --uninstall"),
            ),
            (
                "QuietUninstallString",
                format!(
                    "\"{uninstaller_str}\" --silent uninstall --root \"{target_dir_win}\"",
                    target_dir_win = target_dir.to_string_lossy().replace('/', "\\")
                ),
            ),
        ];
        for (name, val) in pairs {
            key.set_value(name, &val).map_err(|error| {
                EngineError::new(format!("cannot set Uninstall\\{name}: {error}"))
            })?;
        }
        key.set_value("EstimatedSize", &size_kb).map_err(|error| {
            EngineError::new(format!("cannot set Uninstall\\EstimatedSize: {error}"))
        })?;
        key.set_value("NoModify", &1_u32).map_err(|error| {
            EngineError::new(format!("cannot set Uninstall\\NoModify: {error}"))
        })?;
        key.set_value("NoRepair", &1_u32).map_err(|error| {
            EngineError::new(format!("cannot set Uninstall\\NoRepair: {error}"))
        })?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (target_dir, manifest, uninstaller_rel, installed_bytes);
        Ok(())
    }
}

/// Deletes the Windows Add/Remove Programs Uninstall entry (no-op on Unix).
pub(crate) fn remove_windows_uninstall() {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(UNINSTALL_REG_KEY);
    }
}

#[cfg(windows)]
fn create_windows_shortcuts(
    target_dir: &Path,
    components: &[ComponentId],
    runner: &mut impl CommandRunner,
) -> Result<Vec<String>, EngineError> {
    let specs: Vec<(&'static str, &'static str)> = components
        .iter()
        .filter_map(|id| windows_shortcut_spec(*id))
        .collect();
    if specs.is_empty() {
        return Ok(Vec::new());
    }

    let appdata = std::env::var_os("APPDATA")
        .filter(|value| !value.is_empty())
        .map_or_else(
            || crate::user_home_dir().join("AppData").join("Roaming"),
            PathBuf::from,
        );
    let menu_dir = appdata
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Runvil");
    std::fs::create_dir_all(&menu_dir).map_err(|error| {
        EngineError::new(format!(
            "cannot create Start Menu folder {}: {error}",
            menu_dir.display()
        ))
    })?;

    let bin_dir = target_dir.join("bin");
    let mut created = Vec::new();
    for (binary, link_name) in specs {
        let target_exe = bin_dir.join(binary);
        let link_path = menu_dir.join(link_name);
        let script = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $s = $ws.CreateShortcut('{}'); \
             $s.TargetPath = '{}'; \
             $s.WorkingDirectory = '{}'; \
             $s.Save()",
            ps_single_quote(&link_path.to_string_lossy()),
            ps_single_quote(&target_exe.to_string_lossy()),
            ps_single_quote(&bin_dir.to_string_lossy()),
        );
        let output = runner
            .run(
                Path::new("powershell.exe"),
                &[
                    OsString::from("-NoProfile"),
                    OsString::from("-NonInteractive"),
                    OsString::from("-ExecutionPolicy"),
                    OsString::from("Bypass"),
                    OsString::from("-Command"),
                    OsString::from(script),
                ],
            )
            .map_err(|error| {
                EngineError::new(format!("cannot create shortcut {link_name}: {error}"))
            })?;
        if !output.success() {
            return Err(EngineError::new(format!(
                "creating Start Menu shortcut {link_name} failed: {}",
                output.combined_output()
            )));
        }
        created.push(link_path.to_string_lossy().into_owned());
    }
    Ok(created)
}

#[cfg(windows)]
fn windows_shortcut_spec(id: ComponentId) -> Option<(&'static str, &'static str)> {
    match id {
        ComponentId::Workshop => Some(("rv-workshop.exe", "Runvil Workshop.lnk")),
        ComponentId::Assistant => Some(("rv-assistant.exe", "Runvil Assistant.lnk")),
        ComponentId::TeachPad => Some(("teachpad.exe", "TeachPad.lnk")),
        ComponentId::Agent | ComponentId::AgentService => None,
    }
}

#[cfg(windows)]
fn ps_single_quote(value: &str) -> String {
    value.replace('\'', "''")
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
pub(crate) fn create_linux_desktop_entries(
    target_dir: &Path,
    apps_dir: &Path,
    components: &[ComponentId],
) -> Result<Vec<String>, EngineError> {
    let specs: Vec<LinuxDesktopSpec> = components
        .iter()
        .filter_map(|id| linux_desktop_spec(*id))
        .collect();
    if specs.is_empty() {
        return Ok(Vec::new());
    }
    fs::create_dir_all(apps_dir).map_err(|error| {
        EngineError::new(format!(
            "cannot create desktop entries folder {}: {error}",
            apps_dir.display()
        ))
    })?;
    let mut created = Vec::new();
    for spec in specs {
        let exec_path = target_dir.join("bin").join(spec.appimage);
        let icon_path = target_dir.join("icons").join(spec.icon);
        let content = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name={name}\n\
             Comment={comment}\n\
             Exec={exec}\n\
             Icon={icon}\n\
             Terminal=false\n\
             Categories={categories}\n",
            name = spec.name,
            comment = spec.comment,
            exec = format_desktop_exec(&exec_path.to_string_lossy()),
            icon = icon_path.to_string_lossy(),
            categories = spec.categories,
        );
        let dst = apps_dir.join(spec.desktop_id);
        fs::write(&dst, content).map_err(|error| {
            EngineError::new(format!("cannot write {}: {error}", dst.display()))
        })?;
        created.push(dst.to_string_lossy().into_owned());
    }
    Ok(created)
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
struct LinuxDesktopSpec {
    desktop_id: &'static str,
    name: &'static str,
    comment: &'static str,
    appimage: &'static str,
    icon: &'static str,
    categories: &'static str,
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn linux_desktop_spec(id: ComponentId) -> Option<LinuxDesktopSpec> {
    match id {
        ComponentId::Workshop => Some(LinuxDesktopSpec {
            desktop_id: "com.runvil.workshop.desktop",
            name: "Runvil Workshop",
            comment: "Write and run prompts",
            appimage: "Runvil-Workshop.AppImage",
            icon: "runvil-workshop.png",
            categories: "Development;",
        }),
        ComponentId::Assistant => Some(LinuxDesktopSpec {
            desktop_id: "com.runvil.assistant.desktop",
            name: "Runvil Assistant",
            comment: "Desktop chat assistant powered by Runvil",
            appimage: "Runvil-Assistant.AppImage",
            icon: "runvil-assistant.png",
            categories: "Utility;Development;",
        }),
        ComponentId::TeachPad => Some(LinuxDesktopSpec {
            desktop_id: "com.runvil.teachpad.desktop",
            name: "TeachPad",
            comment: "Interactive desktop teaching app powered by Runvil",
            appimage: "TeachPad.AppImage",
            icon: "teachpad.png",
            categories: "Education;",
        }),
        ComponentId::Agent | ComponentId::AgentService => None,
    }
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
pub(crate) fn format_desktop_exec(path: &str) -> String {
    let mut quoted = String::with_capacity(path.len() + 2);
    quoted.push('"');
    for ch in path.chars() {
        if matches!(ch, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(ch);
    }
    quoted.push('"');
    quoted.replace('\\', "\\\\").replace('%', "%%")
}

#[cfg(target_os = "macos")]
fn install_macos_uninstaller_app(
    current_exe: &Path,
    source: &PayloadSource,
    target_dir: &Path,
    runner: &mut impl CommandRunner,
) -> Result<String, EngineError> {
    let rel = "Uninstall Runvil.app";
    let dst_app = target_dir.join(rel);
    if dst_app.exists() {
        let _ = std::fs::remove_dir_all(&dst_app);
    }
    let contents = dst_app.join("Contents");
    let macos_dir = contents.join("MacOS");
    let res_dir = contents.join("Resources");
    std::fs::create_dir_all(&macos_dir).map_err(|error| {
        EngineError::new(format!("cannot create {}: {error}", macos_dir.display()))
    })?;
    std::fs::create_dir_all(&res_dir).map_err(|error| {
        EngineError::new(format!("cannot create {}: {error}", res_dir.display()))
    })?;

    let dst_bin = macos_dir.join("Uninstall Runvil");
    copy_stub_without_payload(current_exe, source, &dst_bin).map_err(|error| {
        EngineError::new(format!("cannot copy macOS uninstaller binary: {error}"))
    })?;

    if let Some(src_app) = suite_payload::find_enclosing_macos_app(current_exe) {
        let src_icns = src_app.join("Contents").join("Resources").join("icon.icns");
        if src_icns.is_file() {
            let _ = std::fs::copy(&src_icns, res_dir.join("icon.icns"));
        }
    }

    let plist = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
    <key>CFBundleName</key>\n\
    <string>Uninstall Runvil</string>\n\
    <key>CFBundleDisplayName</key>\n\
    <string>Uninstall Runvil</string>\n\
    <key>CFBundleIdentifier</key>\n\
    <string>com.runvil.suite.uninstaller</string>\n\
    <key>CFBundleExecutable</key>\n\
    <string>Uninstall Runvil</string>\n\
    <key>CFBundleIconFile</key>\n\
    <string>icon.icns</string>\n\
    <key>CFBundlePackageType</key>\n\
    <string>APPL</string>\n\
    <key>NSHighResolutionCapable</key>\n\
    <true/>\n\
</dict>\n\
</plist>\n";
    std::fs::write(contents.join("Info.plist"), plist).map_err(|error| {
        EngineError::new(format!("cannot write Uninstall Runvil Info.plist: {error}"))
    })?;

    let sign = runner
        .run(
            Path::new("codesign"),
            &[
                OsString::from("--force"),
                OsString::from("--sign"),
                OsString::from("-"),
                dst_app.as_os_str().to_owned(),
            ],
        )
        .map_err(|error| {
            EngineError::new(format!("cannot run codesign on uninstaller: {error}"))
        })?;
    if !sign.success() {
        return Err(EngineError::new(format!(
            "codesign failed on Uninstall Runvil.app: {}",
            sign.combined_output()
        )));
    }
    Ok(rel.to_owned())
}
