# Developing Across Runvil Repositories

Ordinary Cargo commands in each repository use pinned Git revisions and its tracked lockfile. Use the local commands below to work across sibling checkouts.

## Check the whole ecosystem

Use Cargo 1.97 or newer for the separate development lockfile. Check out these repositories next to `runvil`, using the names shown:

```text
runvil/
runvil-agent/
runvil-assistant/
runvil-cloud-providers/
runvil-core/
runvil-plugin-api/
runvil-plugin-mcp/
runvil-plugin-bashkit/
runvil-plugin-rag/
runvil-plugin-std/
runvil-plugin-terminal/
runvil-plugin-urls/
runvil-plugin-web/
```

Run these commands from the `runvil` root. Start with `cargo local-check-all` after changing a shared interface.

```sh
cargo local-check-all
cargo local-build-all
cargo local-test-all
cargo local-clippy-all
```

Each command runs Cargo in all twelve workspaces with their default features. Check and Clippy cover all targets. The [Rust runner](tools/local/src/main.rs) reports failures by repository, continues through the remaining workspaces and returns a failing exit status if any failed.

On the first ecosystem run and whenever a workspace's tracked `Cargo.lock` changes, the runner copies that lockfile to `target/local/Cargo.lock` before applying sibling patches. This keeps unrelated dependencies on their pinned versions when compatible. Later runs reuse the development lockfile.

- `runvil-plugin-api` supplies the local SDK and system bindings to Core and the plugins.
- `runvil-core` supplies the engine and client. Web, Assistant and Agent use local Core crates.
- `runvil-plugin-mcp`, `runvil-plugin-rag`, `runvil-plugin-std`, `runvil-plugin-terminal`, `runvil-plugin-urls` and `runvil-plugin-web` run their own suites as well as participating in consumer integration.
- `runvil-plugin-bashkit` builds and tests against the local SDK even while Agent has it disabled.
- `runvil-cloud-providers` builds and tests the model catalog independently. Testing the generator does not publish a catalog or test how consumers use new metadata.
- `runvil-assistant` checks the assistant workspace against its local Core, Plugin API and plugin checkouts.
- `runvil-agent` tests the application with its active local dependencies.

The `runvil` installer and website, the `runvil-docs` guide and `runvil-design` are outside this check.

## Work in one workspace with local dependencies

For a faster loop, pass the matching config from `../runvil/.cargo/` and the cwd-relative lockfile override when running from a consumer repository root. For example, from `runvil-agent`:

```sh
cargo check --config ../runvil/.cargo/local-agent.toml --config "resolver.lockfile-path='target/local/Cargo.lock'"
cargo build --config ../runvil/.cargo/local-agent.toml --config "resolver.lockfile-path='target/local/Cargo.lock'"
cargo test --config ../runvil/.cargo/local-agent.toml --config "resolver.lockfile-path='target/local/Cargo.lock'"
cargo clippy --config ../runvil/.cargo/local-agent.toml --config "resolver.lockfile-path='target/local/Cargo.lock'"
```

These commands load the chosen `.cargo/local-*.toml` for that invocation and keep the lockfile at `target/local/Cargo.lock` inside the current consumer workspace (passing `resolver.lockfile-path` in a `.cargo/*.toml` file would resolve relative to `../runvil/` instead). Cargo builds from sibling working trees, including uncommitted edits. The first run may fetch Git and registry sources.

## Check which sources Cargo selected

If Cargo reports an unused patch or a sibling edit seems to have no effect, inspect the local dependency graph:

```sh
cargo tree --config ../runvil/.cargo/local-agent.toml --config "resolver.lockfile-path='target/local/Cargo.lock'"
```

Look for sibling paths next to Runvil packages. If you see a Git revision instead, check the patch URL, package name and version requirement. The ecosystem runner checks for Runvil Git dependencies before building. When adding a dependency, put its patch in the configuration used by its consumers: [Plugin API](.cargo/local-api.toml), [Web](.cargo/local-web.toml), [Assistant](.cargo/local-assistant.toml) or [Agent](.cargo/local-agent.toml). Agent includes Web's configuration, which includes the API patches.
