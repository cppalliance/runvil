//! XML definitions and Qt IFW QJSEngine scripts for Runvil Suite.

use super::args::{Platform, SuiteRequest};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DesktopApp {
    Workshop,
    Assistant,
    TeachPad,
}

impl DesktopApp {
    pub(crate) fn package_id(self) -> &'static str {
        match self {
            Self::Workshop => "com.runvil.workshop",
            Self::Assistant => "com.runvil.assistant",
            Self::TeachPad => "com.runvil.teachpad",
        }
    }

    pub(crate) fn display_name(self) -> &'static str {
        match self {
            Self::Workshop => "Runvil Workshop",
            Self::Assistant => "Runvil Assistant",
            Self::TeachPad => "TeachPad",
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::Workshop => "Desktop IDE with prompt editor and chat panel.",
            Self::Assistant => "Desktop chat assistant powered by Runvil.",
            Self::TeachPad => "Interactive desktop teaching app powered by Runvil.",
        }
    }

    pub(crate) fn priority(self) -> u32 {
        match self {
            Self::Workshop => 400,
            Self::Assistant => 300,
            Self::TeachPad => 200,
        }
    }

    pub(crate) fn dependency(self) -> &'static str {
        match self {
            Self::Workshop | Self::Assistant | Self::TeachPad => "com.runvil.agent",
        }
    }

    pub(crate) fn windows_binary_name(self) -> &'static str {
        match self {
            Self::Workshop => "rv-workshop.exe",
            Self::Assistant => "rv-assistant.exe",
            Self::TeachPad => "teachpad.exe",
        }
    }

    pub(crate) fn windows_shortcut_path(self) -> &'static str {
        match self {
            Self::Workshop => "@StartMenuDir@/Runvil/Runvil Workshop.lnk",
            Self::Assistant => "@StartMenuDir@/Runvil/Runvil Assistant.lnk",
            Self::TeachPad => "@StartMenuDir@/Runvil/TeachPad.lnk",
        }
    }

    pub(crate) fn macos_app_name(self) -> &'static str {
        match self {
            Self::Workshop => "Runvil Workshop.app",
            Self::Assistant => "Runvil Assistant.app",
            Self::TeachPad => "TeachPad.app",
        }
    }

    pub(crate) fn linux_appimage_name(self) -> &'static str {
        match self {
            Self::Workshop => "Runvil-Workshop.AppImage",
            Self::Assistant => "Runvil-Assistant.AppImage",
            Self::TeachPad => "TeachPad.AppImage",
        }
    }

    pub(crate) fn linux_icon_name(self) -> &'static str {
        match self {
            Self::Workshop => "runvil-workshop.png",
            Self::Assistant => "runvil-assistant.png",
            Self::TeachPad => "teachpad.png",
        }
    }

    pub(crate) fn linux_desktop_id(self) -> &'static str {
        match self {
            Self::Workshop => "com.runvil.workshop.desktop",
            Self::Assistant => "com.runvil.assistant.desktop",
            Self::TeachPad => "com.runvil.teachpad.desktop",
        }
    }

    pub(crate) fn linux_comment(self) -> &'static str {
        match self {
            Self::Workshop => "Write and run prompts",
            Self::Assistant => "Desktop chat assistant powered by Runvil",
            Self::TeachPad => "Interactive teaching app powered by Runvil",
        }
    }

    pub(crate) fn linux_categories(self) -> &'static str {
        match self {
            Self::Workshop => "Development;",
            Self::Assistant => "Utility;Development;",
            Self::TeachPad => "Education;",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PackageMeta<'a> {
    pub(crate) display_name: &'a str,
    pub(crate) description: &'a str,
    pub(crate) version: &'a str,
    pub(crate) release_date: &'a str,
    pub(crate) priority: u32,
    pub(crate) dependency: Option<&'a str>,
    pub(crate) has_script: bool,
}

pub(crate) fn installer_title(request: &SuiteRequest) -> String {
    if request.nightly {
        "Runvil Suite Nightly".to_owned()
    } else {
        format!("Runvil Suite {}", request.version)
    }
}

pub(crate) fn config_xml(request: &SuiteRequest) -> String {
    let name = if request.nightly {
        "Runvil Suite Nightly"
    } else {
        "Runvil Suite"
    };
    let title = installer_title(request);
    let target_dir = request.platform.target_dir();
    let app_icon = if request.platform.is_windows() || request.platform.is_macos() {
        "\n    <InstallerApplicationIcon>icon</InstallerApplicationIcon>"
    } else {
        ""
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<Installer>\n\
    <Name>{name}</Name>\n\
    <Version>{version}</Version>\n\
    <Title>{title}</Title>\n\
    <Publisher>The C++ Alliance, Inc.</Publisher>\n\
    <ProductUrl>https://github.com/cppalliance/runvil</ProductUrl>\n\
    <TargetDir>{target_dir}</TargetDir>\n\
    <ControlScript>controller.qs</ControlScript>\n\
    <WizardStyle>Modern</WizardStyle>\n\
    <WizardShowPageList>false</WizardShowPageList>\n\
    <WizardDefaultWidth>720</WizardDefaultWidth>\n\
    <WizardDefaultHeight>540</WizardDefaultHeight>\n\
    <Logo>installer-logo.png</Logo>\n\
    <Watermark>installer-watermark.png</Watermark>{app_icon}\n\
    <InstallerWindowIcon>icon.png</InstallerWindowIcon>\n\
    <DisableAuthorizationFallback>true</DisableAuthorizationFallback>\n\
</Installer>\n",
        version = request.version,
    )
}

pub(crate) fn controller_qs() -> String {
    r#"function Controller() {
    if (installer.isInstaller() && systemInfo.productType === "windows") {
        var localAppData = installer.environmentVariable("LOCALAPPDATA");
        if (localAppData && localAppData.length > 0) {
            installer.setValue("TargetDir", localAppData.replace(/\\/g, "/") + "/Programs/Runvil");
        }
    }
}
"#
    .to_owned()
}

pub(crate) fn package_xml(meta: &PackageMeta<'_>) -> String {
    let dependency_tag = meta.dependency.map_or_else(String::new, |dep| {
        format!("\n    <Dependencies>{dep}</Dependencies>")
    });
    let script_tag = if meta.has_script {
        "\n    <Script>installscript.qs</Script>"
    } else {
        ""
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<Package>\n\
    <DisplayName>{display_name}</DisplayName>\n\
    <Description>{description}</Description>\n\
    <Version>{version}</Version>\n\
    <ReleaseDate>{release_date}</ReleaseDate>\n\
    <Default>true</Default>\n\
    <SortingPriority>{priority}</SortingPriority>{dependency_tag}\n\
    <Licenses>\n\
        <License name=\"Boost Software License 1.0\" file=\"LICENSE.txt\"/>\n\
    </Licenses>{script_tag}\n\
</Package>\n",
        display_name = meta.display_name,
        description = meta.description,
        version = meta.version,
        release_date = meta.release_date,
        priority = meta.priority,
    )
}

pub(crate) fn agent_installscript_qs(platform: Platform) -> String {
    let path_ops = if platform.is_windows() {
        WINDOWS_PATH_OPS_JS
    } else {
        UNIX_PATH_OPS_JS
    };
    let bin_name = if platform.is_windows() {
        "runvil.exe"
    } else {
        "runvil"
    };
    let temp_expr = if platform.is_windows() {
        "installer.environmentVariable(\"TEMP\") || installer.environmentVariable(\"TMP\") || target"
    } else {
        "installer.environmentVariable(\"TMPDIR\") || \"/tmp\""
    };
    format!(
        "function Component() {{}}\n\
\n\
{PREPARE_UPGRADE_JS}\n\
\n\
Component.prototype.createOperations = function () {{\n\
    var target = installer.value(\"TargetDir\");\n\
    var binDir = target + \"/bin\";\n\
    var runvilBin = binDir + \"/{bin_name}\";\n\
    var tempDir = {temp_expr};\n\
    var stateFile = tempDir.replace(/\\\\/g, \"/\") + \"/runvil-upgrade-state.json\";\n\
    var isUpgrade = (installer.isInstaller() || installer.isUpdater()) && installer.fileExists(runvilBin);\n\
    installer.setValue(\"runvilIsUpgrade\", isUpgrade ? \"1\" : \"0\");\n\
\n\
    if (isUpgrade && !prepareUpgrade(target, runvilBin, stateFile)) {{\n\
        return;\n\
    }}\n\
\n\
    component.createOperations();\n\
\n\
{path_ops}\n\
\n\
    if (isUpgrade) {{\n\
        component.addOperation(\n\
            \"Execute\",\n\
            runvilBin, \"service\", \"finish-upgrade\", \"--state-file\", stateFile,\n\
            \"UNDOEXECUTE\",\n\
            runvilBin, \"service\", \"uninstall\"\n\
        );\n\
    }} else {{\n\
        component.addOperation(\n\
            \"Execute\",\n\
            runvilBin, \"--version\",\n\
            \"UNDOEXECUTE\",\n\
            runvilBin, \"service\", \"uninstall\"\n\
        );\n\
    }}\n\
}};\n"
    )
}

pub(crate) fn agent_service_installscript_qs(platform: Platform) -> String {
    let bin_name = if platform.is_windows() {
        "runvil.exe"
    } else {
        "runvil"
    };
    let ops = if platform.is_windows() || platform.is_macos() {
        "        component.addOperation(\n\
            \"Execute\",\n\
            runvilBin, \"service\", \"install\",\n\
            \"UNDOEXECUTE\",\n\
            runvilBin, \"service\", \"uninstall\"\n\
        );"
    } else {
        LINUX_SERVICE_OPS_JS
    };
    format!(
        "function Component() {{}}\n\
\n\
Component.prototype.createOperations = function () {{\n\
    component.createOperations();\n\
    if (installer.isInstaller()\n\
        && installer.value(\"runvilIsUpgrade\") !== \"1\"\n\
        && installer.environmentVariable(\"RUNVIL_SKIP_SERVICE_INSTALL\") !== \"1\") {{\n\
        var target = installer.value(\"TargetDir\");\n\
        var runvilBin = target + \"/bin/{bin_name}\";\n\
{ops}\n\
    }}\n\
}};\n"
    )
}

pub(crate) fn desktop_app_installscript_qs(app: DesktopApp, platform: Platform) -> Option<String> {
    if platform.is_windows() {
        let binary = app.windows_binary_name();
        let shortcut = app.windows_shortcut_path();
        Some(format!(
            "function Component() {{}}\n\
\n\
Component.prototype.createOperations = function () {{\n\
    component.createOperations();\n\
    if (systemInfo.productType === \"windows\") {{\n\
        var target = installer.value(\"TargetDir\");\n\
        component.addOperation(\n\
            \"CreateShortcut\",\n\
            target + \"/bin/{binary}\",\n\
            \"{shortcut}\",\n\
            \"workingDirectory=\" + target + \"/bin\"\n\
        );\n\
    }}\n\
}};\n"
        ))
    } else if platform.is_macos() {
        None
    } else {
        let desktop_id = app.linux_desktop_id();
        let display_name = app.display_name();
        let comment = app.linux_comment();
        let appimage = app.linux_appimage_name();
        let icon = app.linux_icon_name();
        let categories = app.linux_categories();
        Some(format!(
            "function Component() {{}}\n\
\n\
{DESKTOP_EXEC_JS}\n\
\n\
Component.prototype.createOperations = function () {{\n\
    component.createOperations();\n\
    if (systemInfo.kernelType === \"linux\") {{\n\
        var target = installer.value(\"TargetDir\");\n\
        component.addOperation(\"CreateDesktopEntry\", \"{desktop_id}\", [\n\
            \"Type=Application\",\n\
            \"Name={display_name}\",\n\
            \"Comment={comment}\",\n\
            \"Exec=\" + desktopExec(target + \"/bin/{appimage}\"),\n\
            \"Icon=\" + target + \"/icons/{icon}\",\n\
            \"Terminal=false\",\n\
            \"Categories={categories}\"\n\
        ].join(\"\\n\"));\n\
    }}\n\
}};\n"
        ))
    }
}

const DESKTOP_EXEC_JS: &str = r#"function desktopExec(path) {
    var quoted = "\"" + path.replace(/["`$\\]/g, "\\$&") + "\"";
    return quoted.replace(/\\/g, "\\\\").replace(/%/g, "%%");
}"#;

const PREPARE_UPGRADE_JS: &str = r#"function prepareUpgrade(target, runvilBin, stateFile) {
    if (!installer.fileExists(runvilBin)) {
        return true;
    }
    while (true) {
        var res = installer.execute(
            runvilBin,
            ["service", "prepare-upgrade", "--install-dir", target, "--state-file", stateFile]
        );
        if (!res || res.length < 2) {
            QMessageBox.critical(
                "runvil.upgrade.spawn",
                "Upgrade Preparation Failed",
                "Could not start " + runvilBin + " service prepare-upgrade.",
                QMessageBox.Ok
            );
            installer.setCancelled();
            return false;
        }
        var output = res[0];
        var code = res[1];
        if (code === 0) {
            return true;
        }
        if (code === 3) {
            var retryBusy = QMessageBox.warning(
                "runvil.upgrade.busy",
                "Runvil Agent Busy",
                "Runvil Agent has active work in progress and cannot be upgraded yet.\n\nWait for active tasks to finish and click Retry, or click Cancel to abort.",
                QMessageBox.Retry | QMessageBox.Cancel,
                QMessageBox.Retry
            );
            if (retryBusy === QMessageBox.Retry) {
                continue;
            }
            installer.setCancelled();
            return false;
        }
        if (code === 4) {
            var retryApps = QMessageBox.warning(
                "runvil.upgrade.openApps",
                "Close Runvil Applications",
                "One or more Runvil applications are still open.\n\nClose Runvil Workshop, Runvil Assistant, and TeachPad, then click Retry, or click Cancel to abort.",
                QMessageBox.Retry | QMessageBox.Cancel,
                QMessageBox.Retry
            );
            if (retryApps === QMessageBox.Retry) {
                continue;
            }
            installer.setCancelled();
            return false;
        }
        QMessageBox.critical(
            "runvil.upgrade.failed",
            "Upgrade Preparation Failed",
            "runvil service prepare-upgrade exited with status " + code + ".\n" + output,
            QMessageBox.Ok
        );
        installer.setCancelled();
        return false;
    }
}"#;

const WINDOWS_PATH_OPS_JS: &str = r#"    if (systemInfo.productType === "windows") {
        var binWin = binDir.replace(/\//g, "\\");
        var psEscaped = binWin.replace(/'/g, "''");
        var broadcast = "$WM_SETTINGCHANGE = 0x001a; " +
            "$sig = '[DllImport(\"user32.dll\", SetLastError=true, CharSet=CharSet.Auto)] public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);'; " +
            "$u = Add-Type -MemberDefinition $sig -Name 'Win32PathBroadcast' -Namespace 'Runvil' -PassThru; " +
            "$r = [UIntPtr]::Zero; " +
            "[void]$u::SendMessageTimeout([IntPtr]0xffff, $WM_SETTINGCHANGE, [UIntPtr]::Zero, 'Environment', 2, 5000, [ref]$r)";
        var addPath = "$d = '" + psEscaped + "'; " +
            "$k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true); " +
            "$v = $k.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames); " +
            "$kind = if ($v) { $k.GetValueKind('Path') } else { [Microsoft.Win32.RegistryValueKind]::ExpandString }; " +
            "$parts = @($v -split ';' | Where-Object { $_ -ne '' }); " +
            "$norm = $d.TrimEnd('\\'); " +
            "if (-not ($parts | Where-Object { $_.TrimEnd('\\') -ieq $norm })) { $parts += $d; $k.SetValue('Path', ($parts -join ';'), $kind) }; " +
            "$k.Close(); " + broadcast;
        var removePath = "$d = '" + psEscaped + "'; " +
            "$k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true); " +
            "$v = $k.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames); " +
            "if ($v) { $kind = $k.GetValueKind('Path'); $norm = $d.TrimEnd('\\'); $parts = @($v -split ';' | Where-Object { $_ -ne '' -and $_.TrimEnd('\\') -ine $norm }); $k.SetValue('Path', ($parts -join ';'), $kind) }; " +
            "$k.Close(); " + broadcast;
        component.addOperation(
            "Execute",
            "powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", addPath,
            "UNDOEXECUTE",
            "powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", removePath
        );
    }"#;

const UNIX_PATH_OPS_JS: &str = r#"    if (systemInfo.kernelType === "darwin" || systemInfo.kernelType === "linux") {
        var addUnixPath =
            "bin_dir=\"$1\"; " +
            "esc=$(printf '%s' \"$bin_dir\" | sed 's/[\\\\\"`$]/\\\\&/g'); " +
            "update_profile() { " +
            "  touch \"$1\"; " +
            "  awk '/^# >>> runvil >>>$/{s=1;next} /^# <<< runvil <<<$/{s=0;next} !s{print}' \"$1\" > \"$1.runvil.tmp\" && mv \"$1.runvil.tmp\" \"$1\"; " +
            "  printf '\\n# >>> runvil >>>\\nexport PATH=\"%s:$PATH\"\\n# <<< runvil <<<\\n' \"$esc\" >> \"$1\"; " +
            "}; " +
            "updated=0; " +
            "for f in \"$HOME/.zshrc\" \"$HOME/.bashrc\" \"$HOME/.profile\"; do " +
            "  if [ -f \"$f\" ]; then update_profile \"$f\"; updated=1; fi; " +
            "done; " +
            "if [ \"$updated\" -eq 0 ]; then " +
            "  if [ \"$(uname -s)\" = \"Darwin\" ]; then update_profile \"$HOME/.zshrc\"; else update_profile \"$HOME/.profile\"; fi; " +
            "fi";
        var removeUnixPath =
            "for f in \"$HOME/.zshrc\" \"$HOME/.bashrc\" \"$HOME/.profile\"; do " +
            "  if [ -f \"$f\" ]; then " +
            "    awk '/^# >>> runvil >>>$/{s=1;next} /^# <<< runvil <<<$/{s=0;next} !s{print}' \"$f\" > \"$f.runvil.tmp\" && mv \"$f.runvil.tmp\" \"$f\"; " +
            "  fi; " +
            "done";
        component.addOperation(
            "Execute",
            "/bin/sh", "-c", addUnixPath, "runvil-path", binDir,
            "UNDOEXECUTE",
            "/bin/sh", "-c", removeUnixPath, "runvil-path"
        );
    }"#;

const LINUX_SERVICE_OPS_JS: &str = r#"        var installLinuxService =
            "if command -v systemctl >/dev/null 2>&1 && systemctl --user show-environment >/dev/null 2>&1; then " +
            "\"$1\" service install; " +
            "else echo \"runvil: systemd --user unavailable; daemon will auto-start on demand\"; fi";
        var uninstallLinuxService =
            "if [ -x \"$1\" ]; then " +
            "\"$1\" service uninstall >/dev/null 2>&1 || true; " +
            "fi";
        component.addOperation(
            "Execute",
            "/bin/sh", "-c", installLinuxService, "runvil-service", runvilBin,
            "UNDOEXECUTE",
            "/bin/sh", "-c", uninstallLinuxService, "runvil-service", runvilBin
        );"#;
