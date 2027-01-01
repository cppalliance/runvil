//! User `PATH` registration and cleanup for Windows and Unix shells.

#[cfg(any(unix, test))]
use std::fs;
use std::path::Path;

use crate::{CommandRunner, EngineError};

#[cfg(any(unix, test))]
const START_MARKER: &str = "# >>> runvil >>>";
#[cfg(any(unix, test))]
const END_MARKER: &str = "# <<< runvil <<<";

/// Adds `bin_dir` to the current user's `PATH`.
pub(crate) fn add_to_user_path(
    bin_dir: &Path,
    runner: &mut impl CommandRunner,
) -> Result<(), EngineError> {
    #[cfg(windows)]
    {
        add_windows_user_path(bin_dir, runner)
    }
    #[cfg(unix)]
    {
        let _ = runner;
        let home = crate::user_home_dir();
        add_unix_user_path(&home, bin_dir, cfg!(target_os = "macos"))
    }
}

/// Removes `bin_dir` from the current user's `PATH`.
pub(crate) fn remove_from_user_path(
    bin_dir: &Path,
    runner: &mut impl CommandRunner,
) -> Result<(), EngineError> {
    #[cfg(windows)]
    {
        remove_windows_user_path(bin_dir, runner)
    }
    #[cfg(unix)]
    {
        let _ = runner;
        let _ = bin_dir;
        let home = crate::user_home_dir();
        remove_unix_user_path(&home)
    }
}

#[cfg(any(unix, test))]
pub(crate) fn add_unix_user_path(
    home: &Path,
    bin_dir: &Path,
    is_macos: bool,
) -> Result<(), EngineError> {
    let escaped = escape_sh_double_quoted(&bin_dir.to_string_lossy());
    let block = format!("\n{START_MARKER}\nexport PATH=\"{escaped}:$PATH\"\n{END_MARKER}\n");
    let candidates = [
        home.join(".zshrc"),
        home.join(".bashrc"),
        home.join(".profile"),
    ];
    let mut updated = false;
    for profile in &candidates {
        if profile.is_file() {
            rewrite_profile_with_block(profile, Some(&block))?;
            updated = true;
        }
    }
    if !updated {
        let fallback = if is_macos {
            home.join(".zshrc")
        } else {
            home.join(".profile")
        };
        rewrite_profile_with_block(&fallback, Some(&block))?;
    }
    Ok(())
}

#[cfg(any(unix, test))]
pub(crate) fn remove_unix_user_path(home: &Path) -> Result<(), EngineError> {
    for name in [".zshrc", ".bashrc", ".profile"] {
        let profile = home.join(name);
        if profile.is_file() {
            rewrite_profile_with_block(&profile, None)?;
        }
    }
    Ok(())
}

#[cfg(any(unix, test))]
fn rewrite_profile_with_block(profile: &Path, append: Option<&str>) -> Result<(), EngineError> {
    let existing = if profile.is_file() {
        fs::read_to_string(profile).map_err(|error| {
            EngineError::new(format!("cannot read {}: {error}", profile.display()))
        })?
    } else {
        String::new()
    };
    let mut cleaned = strip_marker_block(&existing);
    if let Some(block) = append {
        if !cleaned.is_empty() && !cleaned.ends_with('\n') {
            cleaned.push('\n');
        }
        cleaned.push_str(block);
    }
    let tmp = profile.with_extension("runvil.tmp");
    fs::write(&tmp, cleaned)
        .map_err(|error| EngineError::new(format!("cannot write {}: {error}", tmp.display())))?;
    fs::rename(&tmp, profile).map_err(|error| {
        let _ = fs::remove_file(&tmp);
        EngineError::new(format!(
            "cannot replace {} from {}: {error}",
            profile.display(),
            tmp.display()
        ))
    })
}

#[cfg(any(unix, test))]
fn strip_marker_block(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut skipping = false;
    for line in text.lines() {
        if line == START_MARKER {
            skipping = true;
            continue;
        }
        if line == END_MARKER {
            skipping = false;
            continue;
        }
        if !skipping {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

#[cfg(any(unix, test))]
fn escape_sh_double_quoted(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if matches!(ch, '\\' | '"' | '`' | '$') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

#[cfg(windows)]
fn add_windows_user_path(
    bin_dir: &Path,
    runner: &mut impl CommandRunner,
) -> Result<(), EngineError> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, RegType};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let env = hkcu
        .open_subkey_with_flags("Environment", KEY_READ | KEY_WRITE)
        .map_err(|error| EngineError::new(format!("cannot open HKCU\\Environment: {error}")))?;
    let (current, kind) = match env.get_raw_value("Path") {
        Ok(val) => (decode_reg_string(&val.bytes), val.vtype),
        Err(_) => (String::new(), RegType::REG_EXPAND_SZ),
    };
    let bin_str = bin_dir.to_string_lossy().replace('/', "\\");
    let norm = bin_str.trim_end_matches('\\');
    let mut parts: Vec<String> = current
        .split(';')
        .filter(|segment| !segment.is_empty())
        .map(ToOwned::to_owned)
        .collect();
    if !parts
        .iter()
        .any(|segment| segment.trim_end_matches('\\').eq_ignore_ascii_case(norm))
    {
        parts.push(bin_str);
        write_reg_path(&env, &parts.join(";"), kind)?;
        broadcast_windows_env_change(runner);
    }
    Ok(())
}

#[cfg(windows)]
fn remove_windows_user_path(
    bin_dir: &Path,
    runner: &mut impl CommandRunner,
) -> Result<(), EngineError> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(env) = hkcu.open_subkey_with_flags("Environment", KEY_READ | KEY_WRITE) else {
        return Ok(());
    };
    let Ok(val) = env.get_raw_value("Path") else {
        return Ok(());
    };
    let current = decode_reg_string(&val.bytes);
    let bin_str = bin_dir.to_string_lossy().replace('/', "\\");
    let norm = bin_str.trim_end_matches('\\');
    let parts: Vec<String> = current
        .split(';')
        .filter(|segment| {
            !segment.is_empty() && !segment.trim_end_matches('\\').eq_ignore_ascii_case(norm)
        })
        .map(ToOwned::to_owned)
        .collect();
    write_reg_path(&env, &parts.join(";"), val.vtype)?;
    broadcast_windows_env_change(runner);
    Ok(())
}

#[cfg(windows)]
fn decode_reg_string(bytes: &[u8]) -> String {
    let u16s: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|chunk| u16::from_le_bytes(*chunk))
        .take_while(|&unit| unit != 0)
        .collect();
    String::from_utf16_lossy(&u16s)
}

#[cfg(windows)]
fn write_reg_path(
    env: &winreg::RegKey,
    value: &str,
    vtype: winreg::enums::RegType,
) -> Result<(), EngineError> {
    let mut bytes = Vec::with_capacity((value.len() + 1) * 2);
    for unit in value.encode_utf16().chain(std::iter::once(0)) {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    let raw = winreg::RegValue { bytes, vtype };
    env.set_raw_value("Path", &raw).map_err(|error| {
        EngineError::new(format!("cannot update HKCU\\Environment\\Path: {error}"))
    })
}

#[cfg(windows)]
fn broadcast_windows_env_change(runner: &mut impl CommandRunner) {
    use std::ffi::OsString;

    let script = "$WM_SETTINGCHANGE = 0x001a; \
        $sig = '[DllImport(\"user32.dll\", SetLastError=true, CharSet=CharSet.Auto)] public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);'; \
        $u = Add-Type -MemberDefinition $sig -Name 'Win32PathBroadcast' -Namespace 'Runvil' -PassThru; \
        $r = [UIntPtr]::Zero; \
        [void]$u::SendMessageTimeout([IntPtr]0xffff, $WM_SETTINGCHANGE, [UIntPtr]::Zero, 'Environment', 2, 5000, [ref]$r)";
    let _ = runner.run(
        Path::new("powershell.exe"),
        &[
            OsString::from("-NoProfile"),
            OsString::from("-NonInteractive"),
            OsString::from("-ExecutionPolicy"),
            OsString::from("Bypass"),
            OsString::from("-Command"),
            OsString::from(script),
        ],
    );
}
