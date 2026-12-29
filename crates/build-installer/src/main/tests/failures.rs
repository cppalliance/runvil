//! Unit tests for the installer's failure and cancellation paths.

use super::ifw_tests::ifw_found;
use super::installer_tests::{bundle_command, bundled, output, request};
use super::*;

#[test]
fn a_cancel_raced_with_the_bundle_s_completion_fails_and_collects_nothing() {
    for target in ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"] {
        let test_environment = environment();
        let environment = &test_environment.environment;
        let ifw = (!target.ends_with("windows-msvc")).then(ifw_found);
        let mut runner = FakeRunner::with_responses(
            ifw.into_iter()
                .chain([bundled(Vec::new(), FakeResponse::CompletedAndCanceled)])
                .collect(),
        );

        let error = build_installer(&request(target, false), environment, &mut runner)
            .expect_err("bundle completion race");

        assert_eq!(
            error, "Workshop bundle canceled after child completion",
            "{target}"
        );
        assert_eq!(
            runner.commands.last(),
            Some(&bundle_command(environment, target, false)),
            "{target}: no command follows the bundle"
        );
        assert!(!output(environment, target).exists(), "{target}");
    }
}

#[test]
fn malformed_host_output_fails_before_building() {
    let test_environment = environment();
    let environment = &test_environment.environment;
    let mut runner = FakeRunner::with_responses(vec![success("cargo 1.89.0\n")]);

    let error = build_installer(
        &InstallerRequest {
            target: None,
            sign: false,
        },
        environment,
        &mut runner,
    )
    .expect_err("missing host");

    assert!(error.contains("Cargo host triple"), "{error}");
    assert_eq!(runner.commands.len(), 1);
}

#[test]
fn a_failed_unstartable_or_canceled_bundle_collects_nothing() {
    let cases = || {
        [
            (
                failure("bundle broke"),
                "Workshop bundle failed: bundle broke",
            ),
            (
                FakeResponse::SpawnFailed(io::ErrorKind::NotFound, "cargo not found"),
                "Workshop bundle could not start: cargo not found",
            ),
            (
                FakeResponse::CanceledAfterStart,
                "Workshop bundle canceled: canceled",
            ),
        ]
    };
    for target in ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"] {
        for (response, expected) in cases() {
            let test_environment = environment();
            let environment = &test_environment.environment;
            let ifw = (!target.ends_with("windows-msvc")).then(ifw_found);
            let mut runner = FakeRunner::with_responses(
                ifw.into_iter()
                    .chain([bundled(Vec::new(), response)])
                    .collect(),
            );

            let error = build_installer(&request(target, false), environment, &mut runner)
                .expect_err("bundle failure");

            assert_eq!(error, expected, "{target}");
            assert_eq!(
                runner.commands.last(),
                Some(&bundle_command(environment, target, false)),
                "{target}: the bundle is the last command"
            );
            assert!(!output(environment, target).exists(), "{target}");
        }
    }
}

#[test]
fn an_unsupported_target_fails_before_building() {
    let test_environment = environment();
    let mut runner = FakeRunner::default();

    let error = build_installer(
        &request("x86_64-unknown-freebsd", false),
        &test_environment.environment,
        &mut runner,
    )
    .expect_err("unsupported target");

    assert!(error.contains("x86_64-unknown-freebsd"), "{error}");
    assert!(runner.commands.is_empty());
}
