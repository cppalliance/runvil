//! Builds offline Runvil Suite WebView installers across Windows, macOS, and
//! Linux by combining prebuilt component assets with the compiled
//! `runvil-suite-installer` stub via `suite-payload`.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::{Child, ExitCode};
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};

#[path = "main/args.rs"]
mod args;
#[path = "main/runner.rs"]
mod runner;
#[path = "main/stage.rs"]
mod stage;

use args::parse_arguments;
use runner::install_cancel_handler;
use stage::build_suite;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum OutputMode {
    Capture,
    Inherit,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct CommandSpec {
    program: PathBuf,
    args: Vec<OsString>,
    current_dir: PathBuf,
    envs: Vec<(OsString, OsString)>,
    output_mode: OutputMode,
}

#[derive(Debug, Eq, PartialEq)]
struct CommandResult {
    success: bool,
    stdout: String,
    stderr: String,
}

trait CommandRunner {
    /// Refuses to start once a cancel has been requested.
    fn run(&mut self, command: &CommandSpec) -> io::Result<CommandResult>;

    /// Runs a cleanup command directly, even after cancellation has been requested.
    fn run_cleanup(&mut self, command: &CommandSpec) -> io::Result<CommandResult>;
}

#[derive(Debug)]
struct ProcessRunner {
    cancel: CancelController,
}

#[derive(Clone, Debug)]
struct CancelController {
    state: Arc<CancelState>,
}

#[derive(Debug)]
struct CancelState {
    generation: AtomicUsize,
    active_child: Mutex<Option<Child>>,
    termination_error: Mutex<Option<String>>,
}

#[derive(Debug)]
struct SuiteEnvironment {
    cwd: PathBuf,
}

impl SuiteEnvironment {
    fn discover() -> Result<Self, anyhow::Error> {
        let cwd = std::env::current_dir()
            .map_err(|error| anyhow::anyhow!("cannot read current directory: {error}"))?;
        Ok(Self { cwd })
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args
        .iter()
        .any(|argument| argument == "-h" || argument == "--help")
    {
        print!("{}", args::USAGE);
        return ExitCode::SUCCESS;
    }
    let request = match parse_arguments(&args) {
        Ok(request) => request,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let environment = match SuiteEnvironment::discover() {
        Ok(environment) => environment,
        Err(error) => {
            eprintln!("build-suite failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let cancel = match install_cancel_handler() {
        Ok(cancel) => cancel,
        Err(error) => {
            eprintln!("build-suite failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    match build_suite(&request, &environment, &mut ProcessRunner::new(cancel)) {
        Ok(output) => {
            println!("Built {}", output.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("build-suite failed: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
#[path = "main/tests.rs"]
mod tests;
