//! Unit tests for generated Qt IFW XML definitions and QJSEngine scripts.

use std::path::PathBuf;

use crate::args::{Platform, SuiteRequest};
use crate::scripts::{
    DesktopApp, PackageMeta, agent_installscript_qs, agent_service_installscript_qs, config_xml,
    controller_qs, desktop_app_installscript_qs, package_xml,
};

fn request(platform: Platform, nightly: bool) -> SuiteRequest {
    SuiteRequest {
        platform,
        version: "0.3.1".to_owned(),
        nightly,
        assets: PathBuf::from("assets"),
        icons_dir: PathBuf::from("icons"),
        output_dir: PathBuf::from("out"),
        qtifw_dir: None,
    }
}

#[test]
fn config_xml_sets_platform_target_dirs_branding_and_icons() {
    let win = config_xml(&request(Platform::Windows, false));
    assert!(win.contains("<Name>Runvil Suite</Name>"), "{win}");
    assert!(win.contains("<Title>Runvil Suite 0.3.1</Title>"), "{win}");
    assert!(
        win.contains("<TargetDir>@HomeDir@/AppData/Local/Programs/Runvil</TargetDir>"),
        "{win}"
    );
    assert!(
        win.contains("<ControlScript>controller.qs</ControlScript>"),
        "{win}"
    );
    assert!(
        win.contains("<DisableAuthorizationFallback>true</DisableAuthorizationFallback>"),
        "{win}"
    );
    assert!(win.contains("<WizardStyle>Modern</WizardStyle>"), "{win}");
    assert!(win.contains("<Logo>installer-logo.png</Logo>"), "{win}");
    assert!(
        win.contains("<Watermark>installer-watermark.png</Watermark>"),
        "{win}"
    );
    assert!(
        win.contains("<InstallerApplicationIcon>icon</InstallerApplicationIcon>"),
        "{win}"
    );
    assert!(
        win.contains("<InstallerWindowIcon>icon.png</InstallerWindowIcon>"),
        "{win}"
    );

    let mac = config_xml(&request(Platform::MacOsArm, true));
    assert!(mac.contains("<Name>Runvil Suite Nightly</Name>"), "{mac}");
    assert!(mac.contains("<Title>Runvil Suite Nightly</Title>"), "{mac}");
    assert!(
        mac.contains("<TargetDir>@HomeDir@/Applications/Runvil</TargetDir>"),
        "{mac}"
    );
    assert!(
        mac.contains("<InstallerApplicationIcon>icon</InstallerApplicationIcon>"),
        "{mac}"
    );

    let linux = config_xml(&request(Platform::Linux, false));
    assert!(
        linux.contains("<TargetDir>@HomeDir@/.local/share/runvil</TargetDir>"),
        "{linux}"
    );
    assert!(!linux.contains("<InstallerApplicationIcon>"), "{linux}");
}

#[test]
fn controller_qs_resolves_windows_localappdata_target_dir() {
    let script = controller_qs();
    assert!(script.contains("function Controller()"), "{script}");
    assert!(
        script.contains("installer.environmentVariable(\"LOCALAPPDATA\")"),
        "{script}"
    );
    assert!(script.contains("/Programs/Runvil"), "{script}");
    assert!(
        script.contains("installer.setValue(\"TargetDir\""),
        "{script}"
    );
}

#[test]
fn package_xml_includes_priority_default_license_dependencies_and_script() {
    let workshop = package_xml(&PackageMeta {
        display_name: "Runvil Workshop",
        description: "Desktop IDE",
        version: "0.3.1",
        release_date: "2026-12-31",
        priority: 400,
        dependency: Some("com.runvil.agent"),
        has_script: true,
    });
    assert!(
        workshop.contains("<SortingPriority>400</SortingPriority>"),
        "{workshop}"
    );
    assert!(workshop.contains("<Default>true</Default>"), "{workshop}");
    assert!(
        workshop.contains("<Dependencies>com.runvil.agent</Dependencies>"),
        "{workshop}"
    );
    assert!(
        workshop.contains("<Script>installscript.qs</Script>"),
        "{workshop}"
    );
    assert!(workshop.contains("LICENSE.txt"), "{workshop}");

    let mac_teachpad = package_xml(&PackageMeta {
        display_name: "TeachPad",
        description: "Teaching app",
        version: "0.3.1",
        release_date: "2026-12-31",
        priority: 200,
        dependency: None,
        has_script: false,
    });
    assert!(!mac_teachpad.contains("<Dependencies>"), "{mac_teachpad}");
    assert!(!mac_teachpad.contains("<Script>"), "{mac_teachpad}");
}

#[test]
fn agent_installscript_handles_upgrade_path_and_uninstall_on_windows_and_unix() {
    let win = agent_installscript_qs(Platform::Windows);
    assert!(win.contains("prepare-upgrade"), "{win}");
    assert!(win.contains("--install-dir"), "{win}");
    assert!(win.contains("--state-file"), "{win}");
    assert!(win.contains("finish-upgrade"), "{win}");
    assert!(win.contains("UNDOEXECUTE"), "{win}");
    assert!(win.contains("uninstall"), "{win}");
    assert!(win.contains("QMessageBox.Retry"), "{win}");
    assert!(win.contains("QMessageBox.Cancel"), "{win}");
    assert!(win.contains("=== 3"), "{win}");
    assert!(win.contains("=== 4"), "{win}");
    assert!(win.contains("WM_SETTINGCHANGE"), "{win}");
    assert!(
        win.contains("CurrentUser.OpenSubKey('Environment'"),
        "{win}"
    );
    let prepare_pos = win.find("prepare-upgrade").expect("prepare-upgrade");
    let flag_pos = win
        .find("installer.setValue(\"runvilIsUpgrade\"")
        .expect("runvilIsUpgrade");
    let extract_pos = win
        .find("component.createOperations();")
        .expect("createOperations");
    let finish_pos = win.find("finish-upgrade").expect("finish-upgrade");
    assert!(
        flag_pos < extract_pos,
        "runvilIsUpgrade must be set before createOperations"
    );
    assert!(
        prepare_pos < extract_pos,
        "prepare-upgrade must run before overwrite"
    );
    assert!(
        extract_pos < finish_pos,
        "finish-upgrade must run after extract"
    );
    assert!(
        win.contains("if (isUpgrade)"),
        "finish-upgrade must only run when upgrading an existing install: {win}"
    );

    let unix = agent_installscript_qs(Platform::Linux);
    assert!(
        unix.contains("installer.setValue(\"runvilIsUpgrade\""),
        "{unix}"
    );
    assert!(unix.contains("prepare-upgrade"), "{unix}");
    assert!(unix.contains("finish-upgrade"), "{unix}");
    assert!(unix.contains("UNDOEXECUTE"), "{unix}");
    assert!(unix.contains("uninstall"), "{unix}");
    assert!(unix.contains("# >>> runvil >>>"), "{unix}");
    assert!(unix.contains("# <<< runvil <<<"), "{unix}");
    assert!(!unix.contains("WM_SETTINGCHANGE"), "{unix}");
}

#[test]
fn unix_path_script_quotes_profile_paths_without_word_splitting() {
    for platform in [Platform::Linux, Platform::LinuxArm, Platform::MacOsArm] {
        let script = agent_installscript_qs(platform);
        assert!(
            !script.contains("for f in $targets"),
            "must not word-split $targets: {script}"
        );
        assert!(
            !script.contains("targets="),
            "must not accumulate space-delimited targets: {script}"
        );
        assert!(script.contains(r#"\"$HOME/.zshrc\""#), "{script}");
        assert!(script.contains(r#"\"$HOME/.bashrc\""#), "{script}");
        assert!(script.contains(r#"\"$HOME/.profile\""#), "{script}");
    }
}

#[test]
fn desktop_app_installscripts_match_windows_shortcuts_linux_desktop_entries_and_no_nsis() {
    let win_cases = [
        (
            DesktopApp::Workshop,
            "rv-workshop.exe",
            "@StartMenuDir@/Runvil/Runvil Workshop.lnk",
        ),
        (
            DesktopApp::Assistant,
            "rv-assistant.exe",
            "@StartMenuDir@/Runvil/Runvil Assistant.lnk",
        ),
        (
            DesktopApp::TeachPad,
            "teachpad.exe",
            "@StartMenuDir@/Runvil/TeachPad.lnk",
        ),
    ];
    for (app, binary, shortcut) in win_cases {
        let script = desktop_app_installscript_qs(app, Platform::Windows)
            .expect("Windows desktop app script");
        assert!(script.contains("CreateShortcut"), "{script}");
        assert!(script.contains(binary), "{script}");
        assert!(script.contains(shortcut), "{script}");
        assert!(
            !script.contains("/S"),
            "must not run nested NSIS installer: {script}"
        );
    }

    let linux_cases = [
        (
            DesktopApp::Workshop,
            "com.runvil.workshop.desktop",
            "/bin/Runvil-Workshop.AppImage",
            "/icons/runvil-workshop.png",
        ),
        (
            DesktopApp::Assistant,
            "com.runvil.assistant.desktop",
            "/bin/Runvil-Assistant.AppImage",
            "/icons/runvil-assistant.png",
        ),
        (
            DesktopApp::TeachPad,
            "com.runvil.teachpad.desktop",
            "/bin/TeachPad.AppImage",
            "/icons/teachpad.png",
        ),
    ];
    for (app, desktop_id, appimage, icon) in linux_cases {
        let script =
            desktop_app_installscript_qs(app, Platform::Linux).expect("Linux desktop app script");
        assert!(script.contains("CreateDesktopEntry"), "{script}");
        assert!(script.contains(desktop_id), "{script}");
        assert!(script.contains(appimage), "{script}");
        assert!(script.contains(icon), "{script}");
    }

    for app in [
        DesktopApp::Workshop,
        DesktopApp::Assistant,
        DesktopApp::TeachPad,
    ] {
        assert_eq!(app.dependency(), "com.runvil.agent");
        assert!(desktop_app_installscript_qs(app, Platform::MacOsArm).is_none());
        assert!(desktop_app_installscript_qs(app, Platform::MacOsIntel).is_none());
    }
}

#[test]
fn agent_service_installscript_guards_fresh_install_skip_env_and_platform_ops() {
    let win = agent_service_installscript_qs(Platform::Windows);
    assert!(win.contains("installer.isInstaller()"), "{win}");
    assert!(
        win.contains("installer.value(\"runvilIsUpgrade\") !== \"1\""),
        "{win}"
    );
    assert!(
        win.contains("installer.environmentVariable(\"RUNVIL_SKIP_SERVICE_INSTALL\") !== \"1\""),
        "{win}"
    );
    assert!(win.contains("/bin/runvil.exe"), "{win}");
    assert!(win.contains("\"service\", \"install\""), "{win}");
    assert!(win.contains("\"UNDOEXECUTE\""), "{win}");
    assert!(win.contains("\"service\", \"uninstall\""), "{win}");

    let mac = agent_service_installscript_qs(Platform::MacOsArm);
    assert!(mac.contains("/bin/runvil\""), "{mac}");
    assert!(mac.contains("\"service\", \"install\""), "{mac}");
    assert!(mac.contains("\"UNDOEXECUTE\""), "{mac}");
    assert!(mac.contains("\"service\", \"uninstall\""), "{mac}");
    assert!(!mac.contains("systemctl"), "{mac}");

    for linux_platform in [Platform::Linux, Platform::LinuxArm] {
        let linux = agent_service_installscript_qs(linux_platform);
        assert!(
            linux.contains("installer.value(\"runvilIsUpgrade\") !== \"1\""),
            "{linux}"
        );
        assert!(
            linux.contains(
                "installer.environmentVariable(\"RUNVIL_SKIP_SERVICE_INSTALL\") !== \"1\""
            ),
            "{linux}"
        );
        assert!(
            linux.contains("systemctl --user show-environment"),
            "{linux}"
        );
        assert!(linux.contains("service install"), "{linux}");
        assert!(
            linux.contains("daemon will auto-start on demand"),
            "{linux}"
        );
        assert!(linux.contains("\"UNDOEXECUTE\""), "{linux}");
        assert!(linux.contains("service uninstall"), "{linux}");
    }
}
