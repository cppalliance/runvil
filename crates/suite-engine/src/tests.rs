use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use suite_payload::{
    ComponentId, ComponentInput, PayloadMetadata, TargetPlatform, open_file, write_payload_file,
};
use tempfile::TempDir;

use crate::launchers::{create_linux_desktop_entries, format_desktop_exec};
use crate::path_env::{add_unix_user_path, remove_unix_user_path};
use crate::{
    CommandOutput, CommandRunner, EngineEvent, InstallRequest, ProgressSink, SilentProgressSink,
    UninstallRequest, UpgradeBlockReason, UpgradeResolution, install, read_installed_manifest,
    resolve_components, uninstall,
};

#[derive(Default)]
struct FakeRunner {
    calls: Vec<(String, Vec<String>)>,
    next_prepare_codes: Vec<i32>,
}

impl CommandRunner for FakeRunner {
    fn run(&mut self, program: &Path, args: &[OsString]) -> io::Result<CommandOutput> {
        let prog = program.to_string_lossy().into_owned();
        let arg_strs: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        self.calls.push((prog, arg_strs.clone()));

        if arg_strs.get(1).map(String::as_str) == Some("prepare-upgrade")
            && !self.next_prepare_codes.is_empty()
        {
            let code = self.next_prepare_codes.remove(0);
            return Ok(CommandOutput {
                code,
                stdout: String::new(),
                stderr: format!("simulated prepare-upgrade code {code}"),
            });
        }
        Ok(CommandOutput {
            code: 0,
            stdout: "ok".to_owned(),
            stderr: String::new(),
        })
    }
}

struct RetryOnceSink {
    blocked_reasons: Vec<UpgradeBlockReason>,
}

impl ProgressSink for RetryOnceSink {
    fn emit(&mut self, _event: EngineEvent) {}

    fn on_upgrade_blocked(
        &mut self,
        reason: UpgradeBlockReason,
        _detail: &str,
    ) -> UpgradeResolution {
        self.blocked_reasons.push(reason);
        UpgradeResolution::Retry
    }
}

#[test]
fn component_dependency_resolution_always_includes_agent_for_dependents() {
    let available = ComponentId::all_ordered();
    let resolved = resolve_components(&[ComponentId::Workshop], &available);
    assert_eq!(resolved, vec![ComponentId::Agent, ComponentId::Workshop]);

    let only_agent = resolve_components(&[ComponentId::Agent], &available);
    assert_eq!(only_agent, vec![ComponentId::Agent]);
}

#[test]
fn unix_path_block_add_is_idempotent_and_removes_cleanly() {
    let dir = TempDir::new().expect("tempdir");
    let zshrc = dir.path().join(".zshrc");
    fs::write(&zshrc, "export FOO=1\n").expect("write");
    let bin = dir.path().join("Applications/Runvil/bin");

    add_unix_user_path(dir.path(), &bin, true).expect("first add");
    add_unix_user_path(dir.path(), &bin, true).expect("second add");

    let text = fs::read_to_string(&zshrc).expect("read");
    assert_eq!(text.matches("# >>> runvil >>>").count(), 1);
    assert!(text.contains("export FOO=1"));

    remove_unix_user_path(dir.path()).expect("remove");
    let cleaned = fs::read_to_string(&zshrc).expect("read cleaned");
    assert!(!cleaned.contains("# >>> runvil >>>"));
    assert!(cleaned.contains("export FOO=1"));
}

#[test]
fn linux_desktop_entries_quote_exec_paths() {
    let dir = TempDir::new().expect("tempdir");
    let target = dir.path().join("Runvil Install");
    let apps = dir.path().join("applications");
    let created = create_linux_desktop_entries(
        &target,
        &apps,
        &[ComponentId::Workshop, ComponentId::Assistant],
    )
    .expect("create desktop entries");
    assert_eq!(created.len(), 2);
    let content = fs::read_to_string(apps.join("com.runvil.workshop.desktop")).expect("read");
    assert!(content.contains("[Desktop Entry]"));
    assert!(content.contains("Exec=\""));
    assert!(format_desktop_exec("/tmp/a%b").contains("%%"));
}

fn build_test_payload(dir: &TempDir) -> (PathBuf, PathBuf, &'static str) {
    let stub = dir.path().join("stub-exe");
    fs::write(&stub, b"stub-binary").expect("stub");
    let agent_src = dir.path().join("stage-agent");
    let bin_name = if cfg!(windows) {
        "runvil.exe"
    } else {
        "runvil"
    };
    fs::create_dir_all(agent_src.join("bin")).expect("mkdir");
    fs::write(agent_src.join("bin").join(bin_name), b"agent-v1").expect("write");

    let payload_file = dir.path().join("payload.rvsuite");
    write_payload_file(
        &PayloadMetadata {
            version: "0.3.1".to_owned(),
            nightly: false,
            platform: TargetPlatform::Windows,
        },
        &[
            ComponentInput {
                id: ComponentId::Agent,
                source_dir: Some(agent_src),
            },
            ComponentInput {
                id: ComponentId::AgentService,
                source_dir: None,
            },
        ],
        &payload_file,
    )
    .expect("pack");
    (stub, payload_file, bin_name)
}

#[test]
fn install_upgrade_and_uninstall_preserve_user_profile() {
    let dir = TempDir::new().expect("tempdir");
    let (stub, payload_file, bin_name) = build_test_payload(&dir);
    let reader = open_file(&payload_file).expect("open");
    let target = dir.path().join("install-root");
    let sentinel = dir.path().join(".runvil").join("keep-me");
    fs::create_dir_all(sentinel.parent().expect("parent")).expect("mkdir");
    fs::write(&sentinel, "keep").expect("sentinel");

    let mut runner = FakeRunner::default();
    let mut sink = SilentProgressSink;
    let installed = install(
        &reader,
        &InstallRequest {
            target_dir: target.clone(),
            components: vec![ComponentId::Agent, ComponentId::AgentService],
            current_exe: stub.clone(),
            skip_path_update: true,
            skip_os_registration: true,
            skip_service_install: false,
        },
        &mut runner,
        &mut sink,
    )
    .expect("install");

    assert!(target.join("bin").join(bin_name).is_file());
    assert_eq!(
        read_installed_manifest(&target).expect("manifest"),
        installed
    );
    assert!(
        runner
            .calls
            .iter()
            .any(|(_, args)| args == &["service", "install"])
    );

    // Upgrade encountering code 4 (open apps) then succeeding on retry.
    runner.next_prepare_codes = vec![4, 0];
    let mut retry_sink = RetryOnceSink {
        blocked_reasons: Vec::new(),
    };
    install(
        &reader,
        &InstallRequest {
            target_dir: target.clone(),
            components: vec![ComponentId::Agent],
            current_exe: stub.clone(),
            skip_path_update: true,
            skip_os_registration: true,
            skip_service_install: false,
        },
        &mut runner,
        &mut retry_sink,
    )
    .expect("upgrade after retry");
    assert_eq!(
        retry_sink.blocked_reasons,
        vec![UpgradeBlockReason::OpenApps]
    );
    assert!(
        runner.calls.iter().any(
            |(_, args)| args.first().map(String::as_str) == Some("service")
                && args.get(1).map(String::as_str) == Some("finish-upgrade")
        )
    );

    // Clean uninstall removes binaries and preserves sentinel.
    uninstall(
        &UninstallRequest {
            target_dir: target.clone(),
            current_exe: stub,
            skip_path_update: true,
            skip_os_registration: true,
        },
        &mut runner,
        &mut sink,
    )
    .expect("uninstall");

    assert!(!target.join("bin").join(bin_name).exists());
    assert_eq!(fs::read_to_string(&sentinel).expect("sentinel"), "keep");
}
