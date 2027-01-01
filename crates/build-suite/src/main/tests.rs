//! Shared fake command runner and filesystem fixtures for `build-suite` unit tests.

use std::collections::VecDeque;
use std::fmt;
use std::path::Path;

use super::*;

#[path = "tests/args.rs"]
mod args_tests;
#[path = "tests/stage.rs"]
mod stage_tests;

enum FakeResponse {
    Completed(CommandResult),
    /// Runs an effect simulating child filesystem writes, then yields the inner response.
    Act(Box<dyn FnOnce(&CommandSpec)>, Box<FakeResponse>),
}

impl fmt::Debug for FakeResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Completed(result) => write!(formatter, "Completed({result:?})"),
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

fn act(effect: impl FnOnce(&CommandSpec) + 'static, response: FakeResponse) -> FakeResponse {
    FakeResponse::Act(Box::new(effect), Box::new(response))
}

fn write_file(path: &Path, contents: &[u8]) {
    std::fs::create_dir_all(path.parent().expect("parent directory")).expect("create parent");
    std::fs::write(path, contents).expect("write file");
}
