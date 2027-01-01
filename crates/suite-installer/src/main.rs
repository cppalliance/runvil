//! Graphical WebView and headless CLI installer for Runvil Suite.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod cli;
mod gui;
mod ipc;

use std::process::ExitCode;

use cli::{LaunchAction, USAGE, parse_args, run_silent_install, run_silent_uninstall};

fn main() -> ExitCode {
    let exe_path = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("cannot determine current executable path: {error}");
            return ExitCode::FAILURE;
        }
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let action = match parse_args(&args, &exe_path) {
        Ok(action) => action,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };

    let result = match action {
        LaunchAction::Help => {
            print!("{USAGE}");
            Ok(())
        }
        LaunchAction::Version => {
            println!("runvil-suite-installer {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        LaunchAction::SilentInstall {
            root,
            components,
            accept_licenses,
            skip_path,
            skip_register,
        } => run_silent_install(
            &exe_path,
            root,
            components,
            accept_licenses,
            skip_path,
            skip_register,
        ),
        LaunchAction::SilentUninstall {
            root,
            skip_path,
            skip_register,
        } => run_silent_uninstall(&exe_path, &root, skip_path, skip_register),
        LaunchAction::GuiInstall { root } => gui::run_gui(&exe_path, false, root),
        LaunchAction::GuiUninstall { root } => gui::run_gui(&exe_path, true, root),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("runvil-suite-installer: {error}");
            ExitCode::FAILURE
        }
    }
}
