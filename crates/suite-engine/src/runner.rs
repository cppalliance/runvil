//! Subprocess execution abstraction for `suite-engine`.

use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

/// Captured result of running an external command.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandOutput {
    /// Exit status code (`-1` if terminated by signal without a numeric code).
    pub code: i32,
    /// Captured UTF-8 stdout (lossy).
    pub stdout: String,
    /// Captured UTF-8 stderr (lossy).
    pub stderr: String,
}

impl CommandOutput {
    /// Whether the process exited with status `0`.
    #[must_use]
    pub const fn success(&self) -> bool {
        self.code == 0
    }

    /// Combined non-empty diagnostic text from stderr and stdout.
    #[must_use]
    pub fn combined_output(&self) -> String {
        let stderr = self.stderr.trim();
        let stdout = self.stdout.trim();
        match (stderr.is_empty(), stdout.is_empty()) {
            (false, false) => format!("{stderr}\n{stdout}"),
            (false, true) => stderr.to_owned(),
            (true, false) => stdout.to_owned(),
            (true, true) => String::new(),
        }
    }
}

/// Runs external commands needed during install and uninstall.
pub trait CommandRunner {
    /// Executes `program` with `args` and returns its exit code and captured output.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the process could not be spawned.
    fn run(&mut self, program: &Path, args: &[OsString]) -> io::Result<CommandOutput>;
}

/// Default [`CommandRunner`] backed by [`std::process::Command`].
#[derive(Debug, Default)]
pub struct SystemCommandRunner;

impl CommandRunner for SystemCommandRunner {
    fn run(&mut self, program: &Path, args: &[OsString]) -> io::Result<CommandOutput> {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let output = cmd.output()?;
        Ok(CommandOutput {
            code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}
