//! Unit tests for the macOS installer sequences.

use super::ifw_tests::{ifw_built, ifw_commands, ifw_found, installer_path};
use super::installer_tests::{
    bundle, bundled, collect_signature, expected_commands, output, request,
};
use super::*;

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(super) fn collect_files(root: &Path, directory: &Path, files: &mut Vec<String>) {
    for entry in std::fs::read_dir(directory).expect("read directory") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            collect_files(root, &path, files);
        } else {
            let relative = path.strip_prefix(root).expect("under root");
            files.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
}

#[test]
fn macos_signed_collects_the_payload_and_publishes_workshop_s_updater() {
    let mut test_environment = environment();
    set_signing_key(&mut test_environment.environment);
    let environment = &test_environment.environment;
    let target = "aarch64-apple-darwin";
    let macos = bundle(environment, target, "macos");
    let updater = macos.join("Runvil.app.tar.gz");
    let output_root = output(environment, target);
    let mut responses = vec![
        ifw_found(),
        bundled(
            vec![
                macos
                    .join("Runvil.app")
                    .join("Contents")
                    .join("MacOS")
                    .join("runvil-workshop"),
                collect_signature(&updater),
                updater,
            ],
            success(""),
        ),
    ];
    responses.extend(ifw_built(environment, target));
    let mut runner = FakeRunner::with_responses(responses);

    build_installer(&request(target, true), environment, &mut runner).expect("installer");

    let mut expected = expected_commands(environment, target, true);
    expected.extend(ifw_commands(environment, target));
    assert_eq!(runner.commands, expected);
    assert_eq!(
        runner.commands[1].args,
        strings(&["workshop", "bundle", "--target", target, "--sign"])
    );
    assert!(installer_path(environment, target).is_file());
    let payload = output_root.join("payload");
    assert!(
        payload
            .join("Runvil.app")
            .join("Contents")
            .join("MacOS")
            .join("runvil-workshop")
            .is_file()
    );
    let publish = output_root.join("publish");
    let app_updater = publish.join(format!("Runvil_{VERSION}_aarch64.app.tar.gz"));
    assert!(app_updater.is_file());
    assert!(collect_signature(&app_updater).is_file());
    assert_eq!(std::fs::read_dir(&publish).expect("publish").count(), 3);
}

#[test]
fn macos_unsigned_publishes_only_the_dmg() {
    let test_environment = environment();
    let environment = &test_environment.environment;
    let target = "x86_64-apple-darwin";
    let contents = Path::new("Runvil.app").join("Contents");
    let executable = contents.join("MacOS").join("runvil-workshop");
    // Workshop's bundle arrives with the Plugins' libraries inside it.
    let library = contents
        .join("Resources")
        .join("plugins")
        .join("libplugin_std.dylib");
    let macos = bundle(environment, target, "macos");
    let mut responses = vec![
        ifw_found(),
        bundled(
            vec![macos.join(&executable), macos.join(&library)],
            success(""),
        ),
    ];
    responses.extend(ifw_built(environment, target));
    let mut runner = FakeRunner::with_responses(responses);

    build_installer(&request(target, false), environment, &mut runner).expect("installer");

    let mut expected = expected_commands(environment, target, false);
    expected.extend(ifw_commands(environment, target));
    assert_eq!(runner.commands, expected);
    assert_eq!(
        runner.commands[1].args,
        strings(&["workshop", "bundle", "--target", target])
    );
    let payload = output(environment, target).join("payload");
    // The payload holds Workshop's bundle whole, and the bundle has left
    // Tauri's directory.
    assert!(payload.join(&executable).is_file());
    assert!(payload.join(&library).is_file());
    assert!(!macos.join("Runvil.app").exists());
    let installer = installer_path(environment, target);
    assert_eq!(
        installer.file_name().expect("name"),
        format!("Runvil_{VERSION}_x86_64-setup.dmg").as_str()
    );
    assert!(installer.is_file());
    assert_eq!(
        std::fs::read_dir(output(environment, target).join("publish"))
            .expect("publish")
            .count(),
        1
    );
}
