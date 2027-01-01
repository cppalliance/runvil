//! Staging of Qt IFW config, component packages, assets, and installer builds.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::args::{Platform, SuiteRequest};
use super::ifw::{self, Ifw};
use super::runner::run_checked;
use super::scripts::{
    DesktopApp, PackageMeta, agent_installscript_qs, agent_service_installscript_qs, config_xml,
    controller_qs, desktop_app_installscript_qs, installer_title, package_xml,
};
use super::{CommandRunner, CommandSpec, OutputMode, SuiteEnvironment};

const BRANDING_FILES: [&str; 4] = [
    "installer-logo.png",
    "installer-logo@2x.png",
    "installer-watermark.png",
    "installer-watermark@2x.png",
];

const MACOS_INSTALLER_APP: &str = "Runvil Suite Installer.app";

pub(crate) fn build_suite(
    request: &SuiteRequest,
    environment: &SuiteEnvironment,
    runner: &mut impl CommandRunner,
) -> Result<PathBuf, String> {
    let ifw = ifw::locate(
        request.qtifw_dir.as_deref(),
        environment.qtifw_dir.as_deref(),
        environment.path.as_deref(),
        &environment.cwd,
    )?;
    let version_cmd = ifw::version_command(&ifw, &environment.workspace_root);
    let version_output = run_checked(
        runner,
        &version_cmd,
        &format!("`{} --version`", ifw.installerbase.display()),
    )?;
    ifw::check_version(&ifw, &version_output)?;

    let assets = resolve_path(&environment.cwd, &request.assets);
    let icons_dir = resolve_path(&environment.cwd, &request.icons_dir);
    let output_dir = resolve_path(&environment.cwd, &request.output_dir);
    create_dir(&output_dir)?;

    let temp = tempfile::Builder::new()
        .prefix("runvil-suite-stage-")
        .tempdir()
        .map_err(|error| format!("cannot create staging directory: {error}"))?;
    let stage = temp.path();

    stage_config(request, environment, &icons_dir, stage)?;
    stage_agent(request, environment, &assets, stage, runner)?;
    stage_agent_service(request, environment, stage)?;
    for app in [
        DesktopApp::Workshop,
        DesktopApp::Assistant,
        DesktopApp::TeachPad,
    ] {
        stage_desktop_app(
            request,
            environment,
            &assets,
            &icons_dir,
            stage,
            app,
            runner,
        )?;
    }

    run_ifw_build(request, &ifw, stage, &output_dir, runner)
}

fn resolve_path(cwd: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    }
}

fn stage_config(
    request: &SuiteRequest,
    environment: &SuiteEnvironment,
    icons_dir: &Path,
    stage: &Path,
) -> Result<(), String> {
    let config_dir = stage.join("config");
    create_dir(&config_dir)?;
    let branding_dir = environment
        .workspace_root
        .join("crates")
        .join("build-suite")
        .join("ifw")
        .join("config");
    for file in BRANDING_FILES {
        copy_file(&branding_dir.join(file), &config_dir.join(file))?;
    }
    copy_file(&icons_dir.join("icon.png"), &config_dir.join("icon.png"))?;
    if request.platform.is_windows() {
        copy_file(&icons_dir.join("icon.ico"), &config_dir.join("icon.ico"))?;
    } else if request.platform.is_macos() {
        copy_file(&icons_dir.join("icon.icns"), &config_dir.join("icon.icns"))?;
    }
    write_text(&config_dir.join("config.xml"), &config_xml(request))?;
    write_text(&config_dir.join("controller.qs"), &controller_qs())?;
    Ok(())
}

fn write_package_meta(
    license: &Path,
    packages_dir: &Path,
    pkg_id: &str,
    meta: &PackageMeta<'_>,
    script: Option<&str>,
) -> Result<PathBuf, String> {
    let pkg_dir = packages_dir.join(pkg_id);
    let meta_dir = pkg_dir.join("meta");
    let data_dir = pkg_dir.join("data");
    create_dir(&meta_dir)?;
    create_dir(&data_dir)?;
    copy_file(license, &meta_dir.join("LICENSE.txt"))?;
    write_text(&meta_dir.join("package.xml"), &package_xml(meta))?;
    if let Some(script_text) = script {
        write_text(&meta_dir.join("installscript.qs"), script_text)?;
    }
    Ok(data_dir)
}

fn stage_agent(
    request: &SuiteRequest,
    environment: &SuiteEnvironment,
    assets: &Path,
    stage: &Path,
    runner: &mut impl CommandRunner,
) -> Result<(), String> {
    let archive_name = request.platform.agent_archive_name();
    let archive = assets.join(archive_name);
    if !archive.is_file() {
        return Err(format!("missing Agent CLI archive {}", archive.display()));
    }
    let script = agent_installscript_qs(request.platform);
    let meta = PackageMeta {
        display_name: "Runvil Agent CLI",
        description: "Command-line runtime and local service for Runvil.",
        version: &request.version,
        release_date: &environment.release_date,
        priority: 500,
        dependency: None,
        has_script: true,
    };
    let data_dir = write_package_meta(
        &environment.workspace_root.join("LICENSE"),
        &stage.join("packages"),
        "com.runvil.agent",
        &meta,
        Some(&script),
    )?;
    let bin_dir = data_dir.join("bin");
    create_dir(&bin_dir)?;
    extract_archive(
        &archive,
        &bin_dir,
        stage,
        runner,
        "Agent CLI archive extraction (tar)",
    )
}

fn stage_agent_service(
    request: &SuiteRequest,
    environment: &SuiteEnvironment,
    stage: &Path,
) -> Result<(), String> {
    let script = agent_service_installscript_qs(request.platform);
    let meta = PackageMeta {
        display_name: "Runvil Background Service",
        description: "Start the local Runvil daemon automatically at login.",
        version: &request.version,
        release_date: &environment.release_date,
        priority: 450,
        dependency: Some("com.runvil.agent"),
        has_script: true,
    };
    let _data_dir = write_package_meta(
        &environment.workspace_root.join("LICENSE"),
        &stage.join("packages"),
        "com.runvil.agent.service",
        &meta,
        Some(&script),
    )?;
    Ok(())
}

fn stage_desktop_app(
    request: &SuiteRequest,
    environment: &SuiteEnvironment,
    assets: &Path,
    icons_dir: &Path,
    stage: &Path,
    app: DesktopApp,
    runner: &mut impl CommandRunner,
) -> Result<(), String> {
    let optional = app == DesktopApp::TeachPad && request.platform == Platform::LinuxArm;
    let source = match find_desktop_asset(assets, request.platform, app)? {
        Some(found) => found,
        None if optional => return Ok(()),
        None => {
            return Err(format!(
                "missing {} asset in {} for {:?}",
                app.display_name(),
                assets.display(),
                request.platform
            ));
        }
    };
    let script = desktop_app_installscript_qs(app, request.platform);
    let meta = PackageMeta {
        display_name: app.display_name(),
        description: app.description(),
        version: &request.version,
        release_date: &environment.release_date,
        priority: app.priority(),
        dependency: Some(app.dependency()),
        has_script: script.is_some(),
    };
    let data_dir = write_package_meta(
        &environment.workspace_root.join("LICENSE"),
        &stage.join("packages"),
        app.package_id(),
        &meta,
        script.as_deref(),
    )?;
    install_desktop_asset(&source, icons_dir, stage, app, &data_dir, runner)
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
    let arch = platform.arch_tag();
    let suffix = format!("_{arch}.dmg");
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

fn run_ifw_build(
    request: &SuiteRequest,
    ifw: &Ifw,
    stage: &Path,
    output_dir: &Path,
    runner: &mut impl CommandRunner,
) -> Result<PathBuf, String> {
    let final_output = output_dir.join(request.platform.installer_filename(request.nightly));
    if request.platform.is_macos() {
        let dmg_dir = stage.join("dmg");
        create_dir(&dmg_dir)?;
        let app_path = dmg_dir.join(MACOS_INSTALLER_APP);
        let bc_cmd = ifw::binarycreator_command(ifw, stage, &app_path);
        run_checked(runner, &bc_cmd, "Qt IFW binarycreator")?;
        if !app_path.exists() {
            return Err(format!(
                "Qt IFW binarycreator succeeded but wrote nothing at {}",
                app_path.display()
            ));
        }
        let sign_cmd = ifw::adhoc_sign_command(&app_path);
        run_checked(runner, &sign_cmd, "Installer app ad hoc signing (codesign)")?;
        let title = installer_title(request);
        let dmg_cmd = ifw::hdiutil_create_command(&title, &dmg_dir, &final_output);
        run_checked(runner, &dmg_cmd, "DMG wrap (hdiutil)")?;
        if !final_output.is_file() {
            return Err(format!(
                "DMG wrap (hdiutil) succeeded but wrote nothing at {}",
                final_output.display()
            ));
        }
    } else {
        let bc_cmd = ifw::binarycreator_command(ifw, stage, &final_output);
        run_checked(runner, &bc_cmd, "Qt IFW binarycreator")?;
        if !final_output.is_file() {
            return Err(format!(
                "Qt IFW binarycreator succeeded but wrote nothing at {}",
                final_output.display()
            ));
        }
    }
    Ok(final_output)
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

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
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
