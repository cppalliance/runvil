//! Run Cargo in each independent workspace with its own development lock.
use std::env;
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

const WORKSPACES: &[(&str, Option<&str>)] = &[
    ("runvil-plugin-api", None),
    ("runvil-plugin-mcp", Some("local-api.toml")),
    ("runvil-core", Some("local-api.toml")),
    ("runvil-plugin-bashkit", Some("local-api.toml")),
    ("runvil-plugin-rag", Some("local-api.toml")),
    ("runvil-plugin-std", Some("local-api.toml")),
    ("runvil-plugin-terminal", Some("local-api.toml")),
    ("runvil-plugin-urls", Some("local-api.toml")),
    ("runvil-plugin-web", Some("local-web.toml")),
    ("runvil-cloud-providers", None),
    ("runvil-assistant", Some("local-assistant.toml")),
    ("runvil-agent", Some("local-agent.toml")),
];

// Keep third-party versions aligned with the pinned build. Cargo can then
// resolve the sibling patches without upgrading unrelated dependencies.
fn seed_lock(dir: &Path) -> io::Result<()> {
    let local = dir.join("target/local");
    let lock = local.join("Cargo.lock");
    let baseline = local.join("baseline.lock");
    let pinned = fs::read(dir.join("Cargo.lock"))?;
    if !lock.exists() || fs::read(&baseline).ok().as_ref() != Some(&pinned) {
        fs::create_dir_all(&local)?;
        fs::write(lock, &pinned)?;
        fs::write(baseline, pinned)?;
    }
    Ok(())
}

fn run(root: &Path, repo: &str, config: Option<&str>, action: &str) -> Result<(), String> {
    let dir = root.with_file_name(repo);
    if !dir.join("Cargo.toml").is_file() {
        return Err(format!("missing checkout: {}", dir.display()));
    }
    seed_lock(&dir).map_err(|e| format!("cannot seed local lockfile: {e}"))?;
    let cargo = |task: &str| {
        let mut cmd = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        cmd.current_dir(&dir).args([task, "--workspace"]);
        if let Some(file) = config {
            cmd.arg("--config").arg(root.join(".cargo").join(file));
        }
        // Nested Cargo commands in test fixtures need their own lockfiles.
        cmd.args([
            "--config",
            "resolver.lockfile-path='target/local/Cargo.lock'",
        ]);
        cmd
    };

    // Cargo can silently select a Git pin when a local version is incompatible.
    let tree = cargo("tree")
        .args(["--prefix", "none", "--target", "all", "--color", "never"])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| e.to_string())?;
    if !tree.status.success() {
        return Err("dependency resolution failed".into());
    }
    for line in String::from_utf8_lossy(&tree.stdout).lines() {
        if line.contains("github.com/cppalliance/runvil-") {
            return Err(format!("expected a local dependency: {line}"));
        }
    }

    let mut cmd = cargo(action);
    cmd.arg("--locked");
    if matches!(action, "check" | "clippy") {
        cmd.arg("--all-targets");
    }
    let status = cmd.status().map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(status.to_string())
    }
}

fn main() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let action = env::args().nth(1).unwrap_or_default();
    if !matches!(action.as_str(), "check" | "build" | "test" | "clippy")
        || env::args_os().len() != 2
    {
        eprintln!("usage: cargo local-{{check,build,test,clippy}}-all");
        return ExitCode::FAILURE;
    }
    let mut failed = Vec::new();
    for &(repo, config) in WORKSPACES {
        eprintln!("==> {repo}: {action}");
        if let Err(error) = run(root, repo, config, &action) {
            eprintln!("{repo}: {error}");
            failed.push(repo);
        }
    }
    if failed.is_empty() {
        eprintln!("{action} passed in all {} workspaces", WORKSPACES.len());
        ExitCode::SUCCESS
    } else {
        eprintln!("{action} failed in: {}", failed.join(", "));
        ExitCode::FAILURE
    }
}
