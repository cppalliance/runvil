#!/usr/bin/env python3
"""Stage and build one platform's offline Runvil Suite installer using Qt IFW 4.11.1."""

from __future__ import annotations

import argparse
import datetime as dt
import os
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path


def run(cmd: list[str], cwd: Path | None = None) -> None:
    print("+", " ".join(cmd), flush=True)
    subprocess.run(cmd, cwd=cwd, check=True)


def write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def copy_exec(src: Path, dst: Path) -> None:
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst)
    if os.name != "nt":
        dst.chmod(dst.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)


def extract_tar_gz_bin(archive: Path, binary_name: str, dst: Path) -> None:
    with tarfile.open(archive, "r:gz") as tf:
        for member in tf.getmembers():
            if member.isfile() and Path(member.name).name == binary_name:
                f = tf.extractfile(member)
                if f is None:
                    raise RuntimeError(f"cannot read {member.name} from {archive}")
                dst.parent.mkdir(parents=True, exist_ok=True)
                with dst.open("wb") as out:
                    shutil.copyfileobj(f, out)
                if os.name != "nt":
                    dst.chmod(0o755)
                return
    raise RuntimeError(f"{binary_name} not found in {archive}")


def extract_zip_bin(archive: Path, binary_name: str, dst: Path) -> None:
    with zipfile.ZipFile(archive, "r") as zf:
        for name in zf.namelist():
            if Path(name).name.lower() == binary_name.lower():
                dst.parent.mkdir(parents=True, exist_ok=True)
                with zf.open(name) as src, dst.open("wb") as out:
                    shutil.copyfileobj(src, out)
                return
    raise RuntimeError(f"{binary_name} not found in {archive}")


def copy_dmg_app(dmg: Path, app_name: str, dst: Path) -> None:
    with tempfile.TemporaryDirectory(prefix="runvil-dmg-") as td:
        mount = Path(td) / "mnt"
        mount.mkdir()
        run(["hdiutil", "attach", "-nobrowse", "-readonly", "-mountpoint", str(mount), str(dmg)])
        try:
            src_app = mount / app_name
            if not src_app.is_dir():
                raise RuntimeError(f"{app_name} not found in {dmg}")
            dst.parent.mkdir(parents=True, exist_ok=True)
            run(["ditto", str(src_app), str(dst)])
        finally:
            subprocess.run(["hdiutil", "detach", str(mount), "-quiet"], check=False)


def find_single(directory: Path, pattern: str) -> Path:
    matches = sorted(directory.glob(pattern))
    if len(matches) != 1:
        raise RuntimeError(f"expected 1 match for {pattern} in {directory}, found {matches}")
    return matches[0]


DESKTOP_EXEC_JS = r"""
function desktopExec(path) {
    var quoted = "\"" + path.replace(/["`$\\]/g, "\\$&") + "\"";
    return quoted.replace(/\\/g, "\\\\").replace(/%/g, "%%");
}
""".strip()


def make_pkg_xml(
    display_name: str,
    description: str,
    version: str,
    release_date: str,
    priority: int,
    default: bool = True,
    script: bool = False,
) -> str:
    script_tag = "\n    <Script>installscript.qs</Script>" if script else ""
    return f"""<?xml version="1.0" encoding="UTF-8"?>
<Package>
    <DisplayName>{display_name}</DisplayName>
    <Description>{description}</Description>
    <Version>{version}</Version>
    <ReleaseDate>{release_date}</ReleaseDate>
    <Default>{"true" if default else "false"}</Default>
    <SortingPriority>{priority}</SortingPriority>
    <Licenses>
        <License name="Boost Software License 1.0" file="LICENSE.txt"/>
    </Licenses>{script_tag}
</Package>
"""


def find_ifw_tool(qtifw_dir: Path, name: str) -> Path:
    exe = f"{name}.exe" if os.name == "nt" else name
    candidate = qtifw_dir / "bin" / exe
    if not candidate.is_file():
        raise RuntimeError(f"Qt IFW tool not found: {candidate}")
    return candidate


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--platform", required=True, choices=["windows", "macos-arm", "macos-intel", "linux", "linux-arm"])
    parser.add_argument("--version", required=True)
    parser.add_argument("--nightly", action="store_true")
    parser.add_argument("--assets", required=True, type=Path)
    parser.add_argument("--repo-root", required=True, type=Path)
    parser.add_argument("--icons-dir", required=True, type=Path)
    parser.add_argument("--qtifw-dir", required=True, type=Path)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()

    plat = args.platform
    version = args.version
    assets = args.assets.resolve()
    root = args.repo_root.resolve()
    icons = args.icons_dir.resolve()
    out_dir = args.output_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    release_date = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d")

    is_win = plat == "windows"
    is_mac = plat.startswith("macos")
    is_linux = plat.startswith("linux")

    prefix = "Runvil-Suite-Nightly" if args.nightly else "Runvil-Suite"
    title = "Runvil Suite Nightly" if args.nightly else f"Runvil Suite {version}"
    target_dir = "@ApplicationsDir@/Runvil" if is_mac else "@HomeDir@/Runvil"
    installer_names = {
        "windows": f"{prefix}_x64-setup.exe",
        "macos-arm": f"{prefix}_aarch64-setup.dmg",
        "macos-intel": f"{prefix}_x64-setup.dmg",
        "linux": f"{prefix}_amd64-setup.run",
        "linux-arm": f"{prefix}_aarch64-setup.run",
    }
    license_file = root / "LICENSE"
    ifw_assets = root / "crates" / "build-installer" / "ifw" / "config"

    with tempfile.TemporaryDirectory(prefix="runvil-suite-stage-") as td:
        stage = Path(td)
        cfg = stage / "config"
        pkgs = stage / "packages"
        cfg.mkdir(parents=True)
        pkgs.mkdir(parents=True)

        # Copy branding and icons.
        for name in [
            "installer-logo.png",
            "installer-logo@2x.png",
            "installer-watermark.png",
            "installer-watermark@2x.png",
        ]:
            shutil.copy2(ifw_assets / name, cfg / name)
        shutil.copy2(icons / "icon.png", cfg / "icon.png")
        if is_win:
            shutil.copy2(icons / "icon.ico", cfg / "icon.ico")
            app_icon_xml = "\n    <InstallerApplicationIcon>icon</InstallerApplicationIcon>"
        elif is_mac:
            shutil.copy2(icons / "icon.icns", cfg / "icon.icns")
            app_icon_xml = "\n    <InstallerApplicationIcon>icon</InstallerApplicationIcon>"
        else:
            app_icon_xml = ""

        write_text(
            cfg / "config.xml",
            f"""<?xml version="1.0" encoding="UTF-8"?>
<Installer>
    <Name>{"Runvil Suite Nightly" if args.nightly else "Runvil Suite"}</Name>
    <Version>{version}</Version>
    <Title>{title}</Title>
    <Publisher>The C++ Alliance, Inc.</Publisher>
    <ProductUrl>https://github.com/cppalliance/runvil</ProductUrl>
    <TargetDir>{target_dir}</TargetDir>
    <WizardStyle>Modern</WizardStyle>
    <WizardShowPageList>false</WizardShowPageList>
    <WizardDefaultWidth>720</WizardDefaultWidth>
    <WizardDefaultHeight>540</WizardDefaultHeight>
    <Logo>installer-logo.png</Logo>
    <Watermark>installer-watermark.png</Watermark>{app_icon_xml}
    <InstallerWindowIcon>icon.png</InstallerWindowIcon>
    <DisableAuthorizationFallback>true</DisableAuthorizationFallback>
</Installer>
""",
        )

        def add_pkg(
            pkg_id: str,
            display_name: str,
            description: str,
            priority: int,
            default: bool = True,
            script: str | None = None,
        ) -> Path:
            meta = pkgs / pkg_id / "meta"
            data = pkgs / pkg_id / "data"
            meta.mkdir(parents=True, exist_ok=True)
            data.mkdir(parents=True, exist_ok=True)
            shutil.copy2(license_file, meta / "LICENSE.txt")
            write_text(
                meta / "package.xml",
                make_pkg_xml(
                    display_name,
                    description,
                    version,
                    release_date,
                    priority,
                    default=default,
                    script=script is not None,
                ),
            )
            if script is not None:
                write_text(meta / "installscript.qs", script)
            return data

        # 1. Workshop (all 5 platforms)
        workshop_script = None
        if is_win:
            workshop_script = """function Component() {}
Component.prototype.createOperations = function () {
    component.createOperations();
    if (systemInfo.productType === "windows") {
        var target = installer.value("TargetDir");
        component.addOperation("Execute", target + "/installers/Runvil-Workshop-setup.exe", "/S");
    }
};
"""
        elif is_linux:
            workshop_script = f"""function Component() {{}}
{DESKTOP_EXEC_JS}
Component.prototype.createOperations = function () {{
    component.createOperations();
    if (systemInfo.kernelType === "linux") {{
        var target = installer.value("TargetDir");
        component.addOperation("CreateDesktopEntry", "com.runvil.workshop.desktop", [
            "Type=Application",
            "Name=Runvil Workshop",
            "Comment=Write and run prompts",
            "Exec=" + desktopExec(target + "/workshop/Runvil.AppImage"),
            "Icon=" + target + "/workshop/runvil-workshop.png",
            "Terminal=false",
            "Categories=Development;"
        ].join("\\n"));
    }}
}};
"""
        ws_data = add_pkg(
            "com.runvil.workshop",
            "Runvil Workshop",
            "Desktop IDE with prompt editor, chat panel, and local Whisper dictation.",
            500,
            default=True,
            script=workshop_script,
        )
        if is_win:
            src = find_single(assets, "Runvil_*_x64-setup.exe")
            (ws_data / "installers").mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, ws_data / "installers" / "Runvil-Workshop-setup.exe")
        elif plat == "macos-arm":
            copy_dmg_app(assets / "Runvil-Workshop_aarch64.dmg", "Runvil.app", ws_data / "Runvil.app")
        elif plat == "macos-intel":
            copy_dmg_app(assets / "Runvil-Workshop_x64.dmg", "Runvil.app", ws_data / "Runvil.app")
        elif plat == "linux":
            copy_exec(find_single(assets, "Runvil_*_amd64.AppImage"), ws_data / "workshop" / "Runvil.AppImage")
            shutil.copy2(icons / "icon.png", ws_data / "workshop" / "runvil-workshop.png")
        elif plat == "linux-arm":
            copy_exec(find_single(assets, "Runvil_*_aarch64.AppImage"), ws_data / "workshop" / "Runvil.AppImage")
            shutil.copy2(icons / "icon.png", ws_data / "workshop" / "runvil-workshop.png")

        # 2. Assistant (Windows x64)
        if is_win:
            asst_script = """function Component() {}
Component.prototype.createOperations = function () {
    component.createOperations();
    if (systemInfo.productType === "windows") {
        var target = installer.value("TargetDir");
        component.addOperation(
            "CreateShortcut",
            target + "/assistant/runvil-assistant.exe",
            "@StartMenuDir@/Runvil Assistant.lnk",
            "workingDirectory=" + target + "/assistant"
        );
    }
};
"""
            asst_data = add_pkg(
                "com.runvil.assistant",
                "Runvil Assistant",
                "Desktop chat assistant built directly on Runvil Core.",
                400,
                default=True,
                script=asst_script,
            )
            extract_zip_bin(assets / "runvil-assistant-x86_64-pc-windows-msvc.zip", "runvil-assistant.exe", asst_data / "assistant" / "runvil-assistant.exe")

        # 3. Agent CLI (all 5 platforms)
        agent_archive_map = {
            "windows": ("runvil-x86_64-pc-windows-msvc.zip", "runvil.exe", True),
            "macos-arm": ("runvil-aarch64-apple-darwin.tar.gz", "runvil", False),
            "macos-intel": ("runvil-x86_64-apple-darwin.tar.gz", "runvil", False),
            "linux": ("runvil-x86_64-unknown-linux-gnu.tar.gz", "runvil", False),
            "linux-arm": ("runvil-aarch64-unknown-linux-gnu.tar.gz", "runvil", False),
        }
        ag_arch, ag_bin, ag_zip = agent_archive_map[plat]
        ag_data = add_pkg(
            "com.runvil.agent",
            "Runvil Agent CLI",
            "Command-line runtime for running Markdown prompts headlessly.",
            300,
            default=True,
        )
        if ag_zip:
            extract_zip_bin(assets / ag_arch, ag_bin, ag_data / "agent" / ag_bin)
        else:
            extract_tar_gz_bin(assets / ag_arch, ag_bin, ag_data / "agent" / ag_bin)

        # 4. TeachPad (Windows x64, macOS ARM/Intel, Linux x64)
        if plat != "linux-arm":
            tp_script = None
            if is_win:
                tp_script = """function Component() {}
Component.prototype.createOperations = function () {
    component.createOperations();
    if (systemInfo.productType === "windows") {
        var target = installer.value("TargetDir");
        component.addOperation("Execute", target + "/installers/TeachPad-setup.exe", "/S");
    }
};
"""
            elif plat == "linux":
                tp_script = f"""function Component() {{}}
{DESKTOP_EXEC_JS}
Component.prototype.createOperations = function () {{
    component.createOperations();
    if (systemInfo.kernelType === "linux") {{
        var target = installer.value("TargetDir");
        component.addOperation("CreateDesktopEntry", "com.runvil.teachpad.desktop", [
            "Type=Application",
            "Name=TeachPad",
            "Comment=Interactive teaching app powered by Runvil",
            "Exec=" + desktopExec(target + "/teachpad/TeachPad.AppImage"),
            "Terminal=false",
            "Categories=Education;"
        ].join("\\n"));
    }}
}};
"""
            tp_data = add_pkg(
                "com.runvil.teachpad",
                "TeachPad",
                "Interactive desktop teaching app powered by Runvil.",
                200,
                default=True,
                script=tp_script,
            )
            if is_win:
                src = find_single(assets, "TeachPad_*_x64-setup.exe")
                (tp_data / "installers").mkdir(parents=True, exist_ok=True)
                shutil.copy2(src, tp_data / "installers" / "TeachPad-setup.exe")
            elif plat == "macos-arm":
                copy_dmg_app(find_single(assets, "TeachPad_*_aarch64.dmg"), "TeachPad.app", tp_data / "TeachPad.app")
            elif plat == "macos-intel":
                copy_dmg_app(find_single(assets, "TeachPad_*_x64.dmg"), "TeachPad.app", tp_data / "TeachPad.app")
            elif plat == "linux":
                copy_exec(find_single(assets, "TeachPad_*_amd64.AppImage"), tp_data / "teachpad" / "TeachPad.AppImage")

        # 5. Speech models + platform whisper.cpp runtime (checked by default)
        whisper_map = {
            "windows": "whisper-b4938-windows-x86_64.zip",
            "macos-arm": "whisper-b4938-macos-aarch64-metal.zip",
            "macos-intel": "whisper-b4938-macos-x86_64.zip",
            "linux": "whisper-b4938-linux-x86_64.zip",
            "linux-arm": "whisper-b4938-linux-aarch64.zip",
        }
        sp_data = add_pkg(
            "com.runvil.speech",
            "Speech Models and Runtime",
            "Whisper base.en and small.en models, Silero VAD v6.2.0, and the whisper.cpp runtime for this platform.",
            100,
            default=True,
        )
        sp_dir = sp_data / "speech"
        sp_dir.mkdir(parents=True, exist_ok=True)
        for model in ["ggml-base.en.bin", "ggml-small.en.bin", "ggml-silero-v6.2.0.bin", whisper_map[plat]]:
            shutil.copy2(assets / model, sp_dir / model)

        # 6. Optional CUDA whisper.cpp runtime (unchecked by default, Windows/Linux x64)
        cuda_map = {
            "windows": "whisper-b4938-windows-x86_64-cuda.zip",
            "linux": "whisper-b4938-linux-x86_64-cuda.zip",
        }
        if plat in cuda_map:
            cuda_data = add_pkg(
                "com.runvil.speech.cuda",
                "Speech CUDA Runtime (NVIDIA GPU)",
                "Optional whisper.cpp CUDA runtime (includes Blackwell sm_120 support).",
                50,
                default=False,
            )
            cuda_dir = cuda_data / "speech"
            cuda_dir.mkdir(parents=True, exist_ok=True)
            shutil.copy2(assets / cuda_map[plat], cuda_dir / cuda_map[plat])

        # Build installer with Qt IFW binarycreator.
        binarycreator = find_ifw_tool(args.qtifw_dir, "binarycreator")
        installer_file = out_dir / installer_names[plat]
        if is_mac:
            dmg_dir = stage / "dmg"
            dmg_dir.mkdir(parents=True)
            app_path = dmg_dir / "Runvil Suite Installer.app"
            run([
                str(binarycreator),
                "--offline-only",
                "--af", "tar",
                "-c", str(cfg / "config.xml"),
                "-p", str(pkgs),
                str(app_path),
            ], cwd=stage)
            # Ad-hoc sign so macOS does not kill the IFW app at launch.
            run(["codesign", "--force", "--sign", "-", str(app_path)])
            run([
                "hdiutil", "create",
                "-volname", title,
                "-srcfolder", str(dmg_dir),
                "-fs", "HFS+",
                "-format", "UDZO",
                "-ov", str(installer_file),
            ])
        else:
            run([
                str(binarycreator),
                "--offline-only",
                "--af", "tar",
                "-c", str(cfg / "config.xml"),
                "-p", str(pkgs),
                str(installer_file),
            ], cwd=stage)

        print(f"Built {installer_file} ({installer_file.stat().st_size} bytes)", flush=True)


if __name__ == "__main__":
    main()
