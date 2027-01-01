use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use suite_payload::{
    ComponentId, ComponentInput, PayloadMetadata, TargetPlatform, open_file, write_payload_file,
};
use tempfile::TempDir;

use crate::launchers::{create_linux_desktop_entries, format_desktop_exec, remove_launchers};
use crate::path_env::{add_unix_user_path, remove_unix_user_path};
use crate::{
    CommandOutput, CommandRunner, EngineEvent, InstallRequest, InstalledManifest, ProgressSink,
    SilentProgressSink, UninstallRequest, UpgradeBlockReason, UpgradeResolution, install,
    read_installed_manifest, resolve_components, uninstall,
};

#[derive(Default)]
struct FakeRunner {
    calls: Vec<(String, Vec<String>)>,
    next_prepare_codes: Vec<i32>,
    fail_service_install: bool,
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
        if self.fail_service_install
            && arg_strs.first().map(String::as_str) == Some("service")
            && arg_strs.get(1).map(String::as_str) == Some("install")
        {
            return Ok(CommandOutput {
                code: 1,
                stdout: String::new(),
                stderr: "simulated service install failure".to_owned(),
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

fn build_multi_component_payload(dir: &TempDir) -> (PathBuf, PathBuf, &'static str) {
    let stub = dir.path().join("stub-exe");
    fs::write(&stub, b"stub-binary").expect("stub");
    let bin_name = if cfg!(windows) {
        "runvil.exe"
    } else {
        "runvil"
    };
    let agent_src = dir.path().join("stage-agent");
    let workshop_src = dir.path().join("stage-workshop");
    fs::create_dir_all(agent_src.join("bin")).expect("mkdir agent");
    fs::create_dir_all(workshop_src.join("bin")).expect("mkdir workshop");
    fs::write(agent_src.join("bin").join(bin_name), b"agent-v1").expect("write agent");
    fs::write(workshop_src.join("bin").join("workshop.bin"), b"ws-v1").expect("write workshop");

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
            ComponentInput {
                id: ComponentId::Workshop,
                source_dir: Some(workshop_src),
            },
        ],
        &payload_file,
    )
    .expect("pack");
    (stub, payload_file, bin_name)
}

#[test]
fn failed_service_install_preserves_provisional_manifest() {
    let dir = TempDir::new().expect("tempdir");
    let (stub, payload_file, bin_name) = build_multi_component_payload(&dir);
    let reader = open_file(&payload_file).expect("open");
    let failed_target = dir.path().join("failed-service-root");
    let mut failing_runner = FakeRunner {
        fail_service_install: true,
        ..FakeRunner::default()
    };
    let mut sink = SilentProgressSink;
    let svc_err = install(
        &reader,
        &InstallRequest {
            target_dir: failed_target.clone(),
            components: vec![ComponentId::Agent, ComponentId::AgentService],
            current_exe: stub,
            skip_path_update: true,
            skip_os_registration: true,
            skip_service_install: false,
        },
        &mut failing_runner,
        &mut sink,
    )
    .expect_err("service install failure must surface");
    assert!(svc_err.to_string().contains("service install"), "{svc_err}");
    let partial = read_installed_manifest(&failed_target)
        .expect("provisional manifest must exist even when service install fails");
    assert!(!partial.uninstaller_rel.is_empty());
    assert!(partial.files.iter().any(|f| f.ends_with(bin_name)));
}

#[test]
fn upgrade_prunes_obsolete_files_and_uninstall_reports_locked_files() {
    let dir = TempDir::new().expect("tempdir");
    let (stub, payload_file, bin_name) = build_multi_component_payload(&dir);
    let reader = open_file(&payload_file).expect("open");
    let target = dir.path().join("install-root");
    let mut runner = FakeRunner::default();
    let mut sink = SilentProgressSink;

    install(
        &reader,
        &InstallRequest {
            target_dir: target.clone(),
            components: vec![ComponentId::Agent, ComponentId::Workshop],
            current_exe: stub.clone(),
            skip_path_update: true,
            skip_os_registration: true,
            skip_service_install: true,
        },
        &mut runner,
        &mut sink,
    )
    .expect("initial install");
    assert!(target.join("bin").join("workshop.bin").is_file());

    // Upgrade selecting only Agent removes obsolete Workshop files and forgets them cleanly.
    let upgraded = install(
        &reader,
        &InstallRequest {
            target_dir: target.clone(),
            components: vec![ComponentId::Agent],
            current_exe: stub.clone(),
            skip_path_update: true,
            skip_os_registration: true,
            skip_service_install: true,
        },
        &mut runner,
        &mut sink,
    )
    .expect("narrowed upgrade");
    assert!(!target.join("bin").join("workshop.bin").exists());
    assert!(!upgraded.files.iter().any(|f| f.contains("workshop.bin")));

    // Agent-only desktop entry creation does not create an empty apps dir.
    let empty_apps = dir.path().join("empty-apps");
    let created =
        create_linux_desktop_entries(&target, &empty_apps, &[ComponentId::Agent]).expect("ok");
    assert!(created.is_empty());
    assert!(!empty_apps.exists());

    // If a file cannot be removed during uninstall (for example, replaced by a non-empty dir),
    // uninstall returns an error and preserves install-manifest.json for retry.
    let locked_rel = format!("bin/{bin_name}");
    fs::remove_file(target.join(&locked_rel)).expect("remove file");
    fs::create_dir_all(target.join(&locked_rel).join("nested")).expect("make blocker dir");
    let err = uninstall(
        &UninstallRequest {
            target_dir: target.clone(),
            current_exe: stub,
            skip_path_update: true,
            skip_os_registration: true,
        },
        &mut runner,
        &mut sink,
    )
    .expect_err("uninstall must report removal failure");
    assert!(err.to_string().contains("failed to remove"), "{err}");
    let preserved = read_installed_manifest(&target).expect("manifest preserved on failure");
    assert_eq!(preserved.files, vec![locked_rel]);
}

#[test]
fn uninstall_with_empty_uninstaller_rel_preserves_unrelated_files_in_target_dir() {
    let dir = TempDir::new().expect("tempdir");
    let target = dir.path().join("custom-folder");
    fs::create_dir_all(target.join("bin")).expect("mkdir bin");
    let recorded = target.join("bin").join("extra.bin");
    fs::write(&recorded, b"installed-file").expect("write recorded");
    let unrelated = target.join("my-personal-notes.txt");
    fs::write(&unrelated, b"do-not-delete").expect("write unrelated");

    let manifest = InstalledManifest {
        schema_version: 1,
        version: "0.3.1".to_owned(),
        nightly: false,
        install_dir: target.to_string_lossy().into_owned(),
        components: vec![ComponentId::Agent],
        installed_bytes: 14,
        files: vec!["bin/extra.bin".to_owned()],
        launchers: Vec::new(),
        uninstaller_rel: String::new(),
    };
    crate::install::write_install_manifest(&target, &manifest).expect("write manifest");

    let stub = dir.path().join("external-installer");
    fs::write(&stub, b"stub").expect("write stub");
    let mut runner = FakeRunner::default();
    let mut sink = SilentProgressSink;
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
    .expect("uninstall succeeds");

    assert!(!recorded.exists());
    assert_eq!(
        fs::read(&unrelated).expect("unrelated kept"),
        b"do-not-delete"
    );
}

#[test]
fn no_register_upgrade_preserves_launchers_and_failed_launcher_removal_retains_entry() {
    let dir = TempDir::new().expect("tempdir");
    let (stub, payload_file, _bin_name) = build_multi_component_payload(&dir);
    let reader = open_file(&payload_file).expect("open");
    let target = dir.path().join("install-root");
    let mut runner = FakeRunner::default();
    let mut sink = SilentProgressSink;

    let mut initial = install(
        &reader,
        &InstallRequest {
            target_dir: target.clone(),
            components: vec![ComponentId::Agent],
            current_exe: stub.clone(),
            skip_path_update: true,
            skip_os_registration: true,
            skip_service_install: true,
        },
        &mut runner,
        &mut sink,
    )
    .expect("initial install");

    let launcher_file = dir.path().join("workshop.desktop");
    fs::write(&launcher_file, "[Desktop Entry]\n").expect("write launcher");
    let launcher_str = launcher_file.to_string_lossy().into_owned();
    initial.launchers = vec![launcher_str.clone()];
    crate::install::write_install_manifest(&target, &initial).expect("seed launcher");

    // Upgrading with skip_os_registration keeps existing launchers intact in disk and manifest.
    let upgraded = install(
        &reader,
        &InstallRequest {
            target_dir: target.clone(),
            components: vec![ComponentId::Agent],
            current_exe: stub.clone(),
            skip_path_update: true,
            skip_os_registration: true,
            skip_service_install: true,
        },
        &mut runner,
        &mut sink,
    )
    .expect("no-register upgrade");
    assert!(launcher_file.is_file());
    assert_eq!(upgraded.launchers, vec![launcher_str.clone()]);

    // When a launcher cannot be deleted (simulated by a non-empty directory),
    // remove_launchers retains it and uninstall preserves it in the manifest.
    let stuck_dir = dir.path().join("stuck.desktop");
    fs::create_dir_all(stuck_dir.join("nested")).expect("mkdir stuck");
    let stuck_str = stuck_dir.to_string_lossy().into_owned();
    let retained = remove_launchers(&[launcher_str, stuck_str.clone()]);
    assert!(!launcher_file.exists());
    assert_eq!(retained, vec![stuck_str.clone()]);

    let mut with_stuck = read_installed_manifest(&target).expect("read manifest");
    with_stuck.launchers = vec![stuck_str.clone()];
    crate::install::write_install_manifest(&target, &with_stuck).expect("write stuck manifest");

    let err = uninstall(
        &UninstallRequest {
            target_dir: target.clone(),
            current_exe: stub,
            skip_path_update: true,
            skip_os_registration: true,
        },
        &mut runner,
        &mut sink,
    )
    .expect_err("uninstall must fail when launcher removal fails");
    assert!(err.to_string().contains("failed to remove"), "{err}");
    let preserved = read_installed_manifest(&target).expect("manifest preserved");
    assert_eq!(preserved.launchers, vec![stuck_str]);
}
