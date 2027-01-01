//! Staging of Runvil Suite components into `RVSUITE1` offline installers.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use suite_payload::{
    ComponentId, ComponentInput, PayloadMetadata, append_payload_to_stub, write_payload_file,
};

use super::args::{Platform, SuiteRequest};
use super::runner::run_checked;
use super::{CommandRunner, CommandSpec, OutputMode, SuiteEnvironment};

const MACOS_INSTALLER_APP: &str = "Runvil Suite Installer.app";
const MACOS_INSTALLER_BIN: &str = "Runvil Suite Installer";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DesktopApp {
    Assistant,
    Workshop,
    TeachPad,
}

impl DesktopApp {
    const fn component_id(self) -> ComponentId {
        match self {
            Self::Assistant => ComponentId::Assistant,
            Self::Workshop => ComponentId::Workshop,
            Self::TeachPad => ComponentId::TeachPad,
        }
    }

    const fn display_name(self) -> &'static str {
        match self {
            Self::Assistant => "Runvil Assistant",
            Self::Workshop => "Runvil Workshop",
            Self::TeachPad => "TeachPad",
        }
    }

    const fn windows_binary_name(self) -> &'static str {
        match self {
            Self::Assistant => "rv-assistant.exe",
            Self::Workshop => "rv-workshop.exe",
            Self::TeachPad => "teachpad.exe",
        }
    }

    const fn macos_app_name(self) -> &'static str {
        match self {
            Self::Assistant => "Runvil Assistant.app",
            Self::Workshop => "Runvil Workshop.app",
            Self::TeachPad => "TeachPad.app",
        }
    }

    const fn linux_appimage_name(self) -> &'static str {
        match self {
            Self::Assistant => "Runvil-Assistant.AppImage",
            Self::Workshop => "Runvil-Workshop.AppImage",
            Self::TeachPad => "TeachPad.AppImage",
        }
    }

    const fn linux_icon_name(self) -> &'static str {
        match self {
            Self::Assistant => "runvil-assistant.png",
            Self::Workshop => "runvil-workshop.png",
            Self::TeachPad => "teachpad.png",
        }
    }
}

pub(crate) fn build_suite(
    request: &SuiteRequest,
    environment: &SuiteEnvironment,
    runner: &mut impl CommandRunner,
) -> Result<PathBuf, String> {
    let assets = resolve_path(&environment.cwd, &request.assets);
    let icons_dir = resolve_path(&environment.cwd, &request.icons_dir);
    let stub = resolve_path(&environment.cwd, &request.stub);
    let output_dir = resolve_path(&environment.cwd, &request.output_dir);
    if !stub.is_file() {
        return Err(format!("missing installer stub binary {}", stub.display()));
    }
    create_dir(&output_dir)?;

    let temp = tempfile::Builder::new()
        .prefix("runvil-suite-stage-")
        .tempdir()
        .map_err(|error| format!("cannot create staging directory: {error}"))?;
    let stage = temp.path();

    let mut inputs = Vec::new();
    let agent_dir = stage_agent(request, &assets, stage, runner)?;
    inputs.push(ComponentInput {
        id: ComponentId::Agent,
        source_dir: Some(agent_dir),
    });
    inputs.push(ComponentInput {
        id: ComponentId::AgentService,
        source_dir: None,
    });
    for app in [
        DesktopApp::Assistant,
        DesktopApp::Workshop,
        DesktopApp::TeachPad,
    ] {
        if let Some(app_dir) = stage_desktop_app(request, &assets, &icons_dir, stage, app, runner)?
        {
            inputs.push(ComponentInput {
                id: app.component_id(),
                source_dir: Some(app_dir),
            });
        }
    }

    let metadata = PayloadMetadata {
        version: request.version.clone(),
        nightly: request.nightly,
        platform: request.platform.payload_platform(),
    };
    let final_output = output_dir.join(request.platform.installer_filename(request.nightly));
    if request.platform.is_macos() {
        assemble_macos_dmg(
            request,
            &stub,
            &icons_dir,
            &metadata,
            &inputs,
            stage,
            &final_output,
            runner,
        )?;
    } else {
        append_payload_to_stub(&stub, &metadata, &inputs, &final_output)
            .map_err(|error| format!("cannot assemble offline installer: {error}"))?;
    }
    Ok(final_output)
}

fn resolve_path(cwd: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    }
}

fn stage_agent(
    request: &SuiteRequest,
    assets: &Path,
    stage: &Path,
    runner: &mut impl CommandRunner,
) -> Result<PathBuf, String> {
    let archive = assets.join(request.platform.agent_archive_name());
    if !archive.is_file() {
        return Err(format!("missing Agent CLI archive {}", archive.display()));
    }
    let comp_root = stage.join("comp-agent");
    let bin_dir = comp_root.join("bin");
    create_dir(&bin_dir)?;
    extract_archive(
        &archive,
        &bin_dir,
        stage,
        runner,
        "Agent CLI archive extraction (tar)",
    )?;
    Ok(comp_root)
}

fn stage_desktop_app(
    request: &SuiteRequest,
    assets: &Path,
    icons_dir: &Path,
    stage: &Path,
    app: DesktopApp,
    runner: &mut impl CommandRunner,
) -> Result<Option<PathBuf>, String> {
    let optional = app == DesktopApp::TeachPad && request.platform == Platform::LinuxArm;
    let source = match find_desktop_asset(assets, request.platform, app)? {
        Some(found) => found,
        None if optional => return Ok(None),
        None => {
            return Err(format!(
                "missing {} asset in {} for {:?}",
                app.display_name(),
                assets.display(),
                request.platform
            ));
        }
    };
    let comp_root = stage.join(format!("comp-{}", app.component_id().as_str()));
    create_dir(&comp_root)?;
    install_desktop_asset(&source, icons_dir, stage, app, &comp_root, runner)?;
    Ok(Some(comp_root))
}

#[derive(Debug)]
enum DesktopAsset {
    WindowsBinary(PathBuf),
    WindowsZip(PathBuf),
    MacOsApp(PathBuf),
    MacOsDmg(PathBuf),
    LinuxAppImage(PathBuf),
}

fn find_desktop_asset(
    assets: &Path,
    platform: Platform,
    app: DesktopApp,
) -> Result<Option<DesktopAsset>, String> {
    if platform.is_windows() {
        let direct = assets.join(app.windows_binary_name());
        if direct.is_file() {
            return Ok(Some(DesktopAsset::WindowsBinary(direct)));
        }
        let zip_names: &[&str] = match app {
            DesktopApp::Workshop => &[
                "rv-workshop-x86_64-pc-windows-msvc.zip",
                "runvil-workshop-x86_64-pc-windows-msvc.zip",
            ],
            DesktopApp::Assistant => &[
                "rv-assistant-x86_64-pc-windows-msvc.zip",
                "runvil-assistant-x86_64-pc-windows-msvc.zip",
            ],
            DesktopApp::TeachPad => &["teachpad-x86_64-pc-windows-msvc.zip"],
        };
        for name in zip_names {
            let zip = assets.join(name);
            if zip.is_file() {
                return Ok(Some(DesktopAsset::WindowsZip(zip)));
            }
        }
        Ok(None)
    } else if platform.is_macos() {
        find_macos_asset(assets, platform, app)
    } else {
        find_linux_asset(assets, platform, app)
    }
}

fn find_macos_asset(
    assets: &Path,
    platform: Platform,
    app: DesktopApp,
) -> Result<Option<DesktopAsset>, String> {
    let direct = assets.join(app.macos_app_name());
    if direct.is_dir() {
        return Ok(Some(DesktopAsset::MacOsApp(direct)));
    }
    if app == DesktopApp::Workshop {
        let alt = assets.join("Runvil.app");
        if alt.is_dir() {
            return Ok(Some(DesktopAsset::MacOsApp(alt)));
        }
    }
    let suffix = format!("_{}.dmg", platform.arch_tag());
    let prefixes: &[&str] = match app {
        DesktopApp::Workshop => &["Runvil-Workshop"],
        DesktopApp::Assistant => &["Runvil-Assistant"],
        DesktopApp::TeachPad => &["TeachPad"],
    };
    for prefix in prefixes {
        if let Some(dmg) = find_single_matching(assets, prefix, &suffix)? {
            return Ok(Some(DesktopAsset::MacOsDmg(dmg)));
        }
    }
    Ok(None)
}

fn find_linux_asset(
    assets: &Path,
    platform: Platform,
    app: DesktopApp,
) -> Result<Option<DesktopAsset>, String> {
    let direct = assets.join(app.linux_appimage_name());
    if direct.is_file() {
        return Ok(Some(DesktopAsset::LinuxAppImage(direct)));
    }
    let suffix = format!("_{}.AppImage", platform.arch_tag());
    let prefixes: &[&str] = match app {
        DesktopApp::Workshop => &["Runvil-Workshop_", "Runvil_"],
        DesktopApp::Assistant => &["Runvil-Assistant_", "runvil-assistant_"],
        DesktopApp::TeachPad => &["TeachPad_"],
    };
    for prefix in prefixes {
        if let Some(image) = find_single_matching(assets, prefix, &suffix)? {
            return Ok(Some(DesktopAsset::LinuxAppImage(image)));
        }
    }
    Ok(None)
}

fn install_desktop_asset(
    asset: &DesktopAsset,
    icons_dir: &Path,
    stage: &Path,
    app: DesktopApp,
    data_dir: &Path,
    runner: &mut impl CommandRunner,
) -> Result<(), String> {
    match asset {
        DesktopAsset::WindowsBinary(src) => {
            let bin_dir = data_dir.join("bin");
            create_dir(&bin_dir)?;
            copy_file(src, &bin_dir.join(app.windows_binary_name()))
        }
        DesktopAsset::WindowsZip(zip) => {
            let bin_dir = data_dir.join("bin");
            create_dir(&bin_dir)?;
            extract_archive(
                zip,
                &bin_dir,
                stage,
                runner,
                &format!("{} archive extraction (tar)", app.display_name()),
            )?;
            let expected = bin_dir.join(app.windows_binary_name());
            if !expected.is_file() {
                return Err(format!(
                    "{} archive {} did not contain expected binary {}",
                    app.display_name(),
                    zip.display(),
                    app.windows_binary_name()
                ));
            }
            Ok(())
        }
        DesktopAsset::MacOsApp(src_app) => {
            let dst_app = data_dir.join(app.macos_app_name());
            run_ditto(src_app, &dst_app, stage, runner)
        }
        DesktopAsset::MacOsDmg(dmg) => {
            let dst_app = data_dir.join(app.macos_app_name());
            copy_app_from_dmg(dmg, app, &dst_app, stage, runner)
        }
        DesktopAsset::LinuxAppImage(src) => {
            let bin_dir = data_dir.join("bin");
            let icons_out = data_dir.join("icons");
            create_dir(&bin_dir)?;
            create_dir(&icons_out)?;
            let dst = bin_dir.join(app.linux_appimage_name());
            copy_file(src, &dst)?;
            #[cfg(unix)]
            make_executable(&dst)?;
            let icon_src = icons_dir.join(app.linux_icon_name());
            let chosen_icon = if icon_src.is_file() {
                icon_src
            } else {
                icons_dir.join("icon.png")
            };
            copy_file(&chosen_icon, &icons_out.join(app.linux_icon_name()))
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "macOS bundle assembly takes staged paths and metadata without a throwaway struct"
)]
fn assemble_macos_dmg(
    request: &SuiteRequest,
    stub: &Path,
    icons_dir: &Path,
    metadata: &PayloadMetadata,
    inputs: &[ComponentInput],
    stage: &Path,
    final_dmg: &Path,
    runner: &mut impl CommandRunner,
) -> Result<(), String> {
    let dmg_dir = stage.join("dmg");
    let app_dir = dmg_dir.join(MACOS_INSTALLER_APP);
    let contents = app_dir.join("Contents");
    let macos_dir = contents.join("MacOS");
    let res_dir = contents.join("Resources");
    create_dir(&macos_dir)?;
    create_dir(&res_dir)?;

    let dst_bin = macos_dir.join(MACOS_INSTALLER_BIN);
    copy_file(stub, &dst_bin)?;
    #[cfg(unix)]
    make_executable(&dst_bin)?;

    let icns = icons_dir.join("icon.icns");
    if icns.is_file() {
        copy_file(&icns, &res_dir.join("icon.icns"))?;
    }

    write_payload_file(metadata, inputs, &res_dir.join("payload.rvsuite"))
        .map_err(|error| format!("cannot write macOS payload.rvsuite: {error}"))?;

    let title = if request.nightly {
        "Runvil Suite Nightly".to_owned()
    } else {
        format!("Runvil Suite {}", request.version)
    };
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
    <key>CFBundleName</key>\n\
    <string>{MACOS_INSTALLER_BIN}</string>\n\
    <key>CFBundleDisplayName</key>\n\
    <string>{title}</string>\n\
    <key>CFBundleIdentifier</key>\n\
    <string>com.runvil.suite.installer</string>\n\
    <key>CFBundleVersion</key>\n\
    <string>{version}</string>\n\
    <key>CFBundleShortVersionString</key>\n\
    <string>{version}</string>\n\
    <key>CFBundleExecutable</key>\n\
    <string>{MACOS_INSTALLER_BIN}</string>\n\
    <key>CFBundleIconFile</key>\n\
    <string>icon.icns</string>\n\
    <key>CFBundlePackageType</key>\n\
    <string>APPL</string>\n\
    <key>NSHighResolutionCapable</key>\n\
    <true/>\n\
</dict>\n\
</plist>\n",
        version = request.version,
    );
    fs::write(contents.join("Info.plist"), plist)
        .map_err(|error| format!("cannot write Info.plist: {error}"))?;

    let sign_cmd = CommandSpec {
        program: PathBuf::from("codesign"),
        args: vec![
            OsString::from("--force"),
            OsString::from("--sign"),
            OsString::from("-"),
            app_dir.as_os_str().to_owned(),
        ],
        current_dir: dmg_dir.clone(),
        envs: Vec::new(),
        output_mode: OutputMode::Inherit,
    };
    run_checked(runner, &sign_cmd, "Installer app ad hoc signing (codesign)")?;

    let dmg_cmd = CommandSpec {
        program: PathBuf::from("hdiutil"),
        args: vec![
            OsString::from("create"),
            OsString::from("-volname"),
            OsString::from(&title),
            OsString::from("-srcfolder"),
            dmg_dir.as_os_str().to_owned(),
            OsString::from("-fs"),
            OsString::from("HFS+"),
            OsString::from("-format"),
            OsString::from("UDZO"),
            OsString::from("-ov"),
            final_dmg.as_os_str().to_owned(),
        ],
        current_dir: dmg_dir,
        envs: Vec::new(),
        output_mode: OutputMode::Inherit,
    };
    run_checked(runner, &dmg_cmd, "DMG wrap (hdiutil)")?;
    if !final_dmg.is_file() {
        return Err(format!(
            "DMG wrap (hdiutil) succeeded but wrote nothing at {}",
            final_dmg.display()
        ));
    }
    Ok(())
}

fn copy_app_from_dmg(
    dmg: &Path,
    app: DesktopApp,
    dst_app: &Path,
    stage: &Path,
    runner: &mut impl CommandRunner,
) -> Result<(), String> {
    let mount_temp = tempfile::Builder::new()
        .prefix("runvil-dmg-")
        .tempdir_in(stage)
        .map_err(|error| format!("cannot create DMG mount directory: {error}"))?;
    let mount = mount_temp.path().join("mnt");
    create_dir(&mount)?;
    let attach = CommandSpec {
        program: PathBuf::from("hdiutil"),
        args: vec![
            OsString::from("attach"),
            OsString::from("-nobrowse"),
            OsString::from("-readonly"),
            OsString::from("-mountpoint"),
            mount.as_os_str().to_owned(),
            dmg.as_os_str().to_owned(),
        ],
        current_dir: stage.to_path_buf(),
        envs: Vec::new(),
        output_mode: OutputMode::Inherit,
    };
    run_checked(runner, &attach, "DMG mount (hdiutil attach)")?;

    let copy_result = (|| {
        let primary = mount.join(app.macos_app_name());
        let src_app = if primary.is_dir() {
            primary
        } else if app == DesktopApp::Workshop && mount.join("Runvil.app").is_dir() {
            mount.join("Runvil.app")
        } else {
            return Err(format!(
                "{} not found inside {}",
                app.macos_app_name(),
                dmg.display()
            ));
        };
        run_ditto(&src_app, dst_app, stage, runner)
    })();

    let detach = CommandSpec {
        program: PathBuf::from("hdiutil"),
        args: vec![
            OsString::from("detach"),
            mount.as_os_str().to_owned(),
            OsString::from("-quiet"),
        ],
        current_dir: stage.to_path_buf(),
        envs: Vec::new(),
        output_mode: OutputMode::Inherit,
    };
    let _ = runner.run_cleanup(&detach);
    copy_result
}

fn run_ditto(
    src: &Path,
    dst: &Path,
    cwd: &Path,
    runner: &mut impl CommandRunner,
) -> Result<(), String> {
    let command = CommandSpec {
        program: PathBuf::from("ditto"),
        args: vec![src.as_os_str().to_owned(), dst.as_os_str().to_owned()],
        current_dir: cwd.to_path_buf(),
        envs: Vec::new(),
        output_mode: OutputMode::Inherit,
    };
    run_checked(runner, &command, "macOS app bundle copy (ditto)")?;
    Ok(())
}

fn extract_archive(
    archive: &Path,
    destination: &Path,
    cwd: &Path,
    runner: &mut impl CommandRunner,
    label: &str,
) -> Result<(), String> {
    let command = CommandSpec {
        program: PathBuf::from("tar"),
        args: vec![
            OsString::from("-xf"),
            archive.as_os_str().to_owned(),
            OsString::from("-C"),
            destination.as_os_str().to_owned(),
        ],
        current_dir: cwd.to_path_buf(),
        envs: Vec::new(),
        output_mode: OutputMode::Inherit,
    };
    run_checked(runner, &command, label)?;
    Ok(())
}

fn find_single_matching(
    directory: &Path,
    prefix: &str,
    suffix: &str,
) -> Result<Option<PathBuf>, String> {
    let entries = fs::read_dir(directory)
        .map_err(|error| format!("cannot read {}: {error}", directory.display()))?;
    let mut matches = Vec::new();
    for entry in entries {
        let entry = entry
            .map_err(|error| format!("cannot read entry in {}: {error}", directory.display()))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.len() >= prefix.len() + suffix.len()
            && name.starts_with(prefix)
            && name.ends_with(suffix)
        {
            matches.push(path);
        }
    }
    matches.sort();
    match matches.len() {
        0 => Ok(None),
        1 => Ok(matches.into_iter().next()),
        _ => Err(format!(
            "expected at most 1 match for {prefix}*{suffix} in {}, found {}",
            directory.display(),
            matches
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

fn create_dir(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path)
        .map_err(|error| format!("cannot create directory {}: {error}", path.display()))
}

fn copy_file(source: &Path, destination: &Path) -> Result<(), String> {
    fs::copy(source, destination).map(|_| ()).map_err(|error| {
        format!(
            "cannot copy {} to {}: {error}",
            source.display(),
            destination.display()
        )
    })
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt as _;

    let metadata = fs::metadata(path)
        .map_err(|error| format!("cannot read metadata for {}: {error}", path.display()))?;
    let mut permissions = metadata.permissions();
    permissions.set_mode(permissions.mode() | 0o755);
    fs::set_permissions(path, permissions)
        .map_err(|error| format!("cannot set executable bit on {}: {error}", path.display()))
}
