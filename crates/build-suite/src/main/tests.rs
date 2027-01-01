//! Shared fake command runner and filesystem fixtures for `build-suite` unit tests.

use std::collections::VecDeque;
use std::fmt;
use std::path::Path;

use super::*;

#[path = "tests/args.rs"]
mod args_tests;
#[path = "tests/ifw.rs"]
mod ifw_tests;
#[path = "tests/scripts.rs"]
mod scripts_tests;
#[path = "tests/stage.rs"]
mod stage_tests;

enum FakeResponse {
    Completed(CommandResult),
    SpawnFailed(io::ErrorKind, &'static str),
    /// Runs an effect simulating child filesystem writes, then yields the inner response.
    Act(Box<dyn FnOnce(&CommandSpec)>, Box<FakeResponse>),
}

impl fmt::Debug for FakeResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Completed(result) => write!(formatter, "Completed({result:?})"),
            Self::SpawnFailed(kind, message) => {
                write!(formatter, "SpawnFailed({kind:?}, {message})")
            }
            Self::Act(_, response) => write!(formatter, "Act({response:?})"),
        }
    }
}

#[derive(Debug, Default)]
struct FakeRunner {
    responses: VecDeque<FakeResponse>,
    commands: Vec<CommandSpec>,
    canceled: bool,
}

impl FakeRunner {
    fn with_responses(responses: Vec<FakeResponse>) -> Self {
        Self {
            responses: responses.into(),
            commands: Vec::new(),
            canceled: false,
        }
    }

    fn answer(command: &CommandSpec, response: FakeResponse) -> io::Result<CommandResult> {
        match response {
            FakeResponse::Completed(result) => Ok(result),
            FakeResponse::SpawnFailed(kind, message) => Err(io::Error::new(kind, message)),
            FakeResponse::Act(effect, inner) => {
                effect(command);
                Self::answer(command, *inner)
            }
        }
    }
}

impl CommandRunner for FakeRunner {
    fn run(&mut self, command: &CommandSpec) -> io::Result<CommandResult> {
        if self.canceled {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "canceled"));
        }
        self.commands.push(command.clone());
        let response = self
            .responses
            .pop_front()
            .unwrap_or_else(|| panic!("unexpected command: {command:?}"));
        let result = Self::answer(command, response);
        if let Err(ref error) = result
            && error.kind() == io::ErrorKind::Interrupted
        {
            self.canceled = true;
        }
        result
    }

    fn run_cleanup(&mut self, command: &CommandSpec) -> io::Result<CommandResult> {
        self.commands.push(command.clone());
        let response = self
            .responses
            .pop_front()
            .unwrap_or_else(|| panic!("unexpected cleanup command: {command:?}"));
        Self::answer(command, response)
    }
}

fn success(stdout: &str) -> FakeResponse {
    FakeResponse::Completed(CommandResult {
        success: true,
        stdout: stdout.to_owned(),
        stderr: String::new(),
    })
}

fn failure(stderr: &str) -> FakeResponse {
    FakeResponse::Completed(CommandResult {
        success: false,
        stdout: String::new(),
        stderr: stderr.to_owned(),
    })
}

fn act(effect: impl FnOnce(&CommandSpec) + 'static, response: FakeResponse) -> FakeResponse {
    FakeResponse::Act(Box::new(effect), Box::new(response))
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repository root")
        .to_path_buf()
}

fn write_file(path: &Path, contents: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("parent directory")).expect("create parent");
    std::fs::write(path, contents).expect("write file");
}

fn fake_ifw(root: &Path) -> PathBuf {
    let dir = root.join("qtifw");
    for stem in ["binarycreator", "installerbase"] {
        write_file(&dir.join("bin").join(ifw::exe_name(stem)), b"ifw");
    }
    dir
}

fn ifw_version_ok() -> FakeResponse {
    success(&format!(
        "IFW Version: {}, built with Qt 6.9.3.\nBuild date: Dec 02 2026\n",
        ifw::IFW_VERSION
    ))
}
