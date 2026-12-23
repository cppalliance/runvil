//! The landing page: hero showcase, interactive quickstart, feature highlights,
//! and a reference table with one row per rustdoc site and per staged book, so
//! a new site or book adds its row with no edit here.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use super::RUSTDOC_SITES;

const TITLE: &str = "Runvil - Deterministic Prompting Engine";

/// The landing page: Amber & Steel product showcase followed by the reference
/// directory with one row per entry in `RUSTDOC_SITES`, in order, then one per
/// book in `books`, each read from the `title` and `description` under `[book]`
/// in its `book.toml` staged under `staged`.
pub(super) fn page(staged: &Path, books: &[OsString]) -> Result<String, String> {
    let mut rows = String::new();
    for (dir, krate, covers) in RUSTDOC_SITES {
        push_row(&mut rows, dir, krate, "API reference", covers);
    }
    for book in books {
        let book = book.to_string_lossy();
        let (title, description) = book_text(&staged.join(&*book).join("book.toml"))?;
        push_row(&mut rows, &book, &title, "Guide", &description);
    }
    Ok(render_html(&rows))
}

/// Appends the row linking to `<dir>/index.html` under the site root.
fn push_row(rows: &mut String, dir: &str, name: &str, kind: &str, covers: &str) {
    let _ = writeln!(
        rows,
        "<tr><td><a href=\"{}/index.html\">{}</a></td><td class=\"kind-cell\">{kind}</td><td class=\"covers-cell\">{}</td></tr>",
        escape(dir),
        escape(name),
        escape(covers)
    );
}

fn render_html(rows: &str) -> String {
    TEMPLATE.replace("{TITLE}", TITLE).replace("{ROWS}", rows)
}

const TEMPLATE: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{TITLE}</title>
<link rel="stylesheet" href="style.css">
</head>
<body>
<div class="wrap">
  <header class="topbar">
    <div class="brand mono"><span class="led"></span><span>runvil</span><span class="brand-sub">/ deterministic prompting engine</span></div>
    <nav class="mono">
      <a href="#mcp">mcp</a>
      <a href="#credentials">credentials</a>
      <a href="#docs">docs</a>
      <a href="#reference">reference</a>
      <a class="nav-accent" href="https://github.com/cppalliance/runvil-agent">github &rarr;</a>
    </nav>
  </header>

  <section class="hero-card">
    <img src="assets/hero-ribbon.jpg" alt="Runvil - Deterministic Prompting Engine">
    <div class="hero-body">
      <div>
        <div class="status-pill mono"><span class="led"></span> Markdown + Lua 5.5 &middot; SQLite Replay &middot; Built-in MCP</div>
        <h1>Deterministic prompt engineering for humans &amp; coding agents.</h1>
        <p class="lead">
          Pair Markdown prose with sandboxed Lua 5.5 so multi-step prompts execute with repeatable control flow, parallel fan-out, time-travel replay, and hard per-section token accounting.
        </p>
        <div class="install-box">
          <div class="install-head">
            <div>
              <button class="itab active" data-os="unix" type="button">macOS / Linux</button>
              <button class="itab" data-os="win" type="button">Windows</button>
            </div>
            <span class="mono install-meta">SHA256 verified</span>
          </div>
          <div class="cmd-row mono">
            <span class="cmd-text" data-unix="sh -c 'script=&quot;$(curl -fsSL https://raw.githubusercontent.com/cppalliance/runvil-agent/master/install.sh)&quot; &amp;&amp; sh -c &quot;$script&quot;'" data-win="&amp; ([scriptblock]::Create((irm https://raw.githubusercontent.com/cppalliance/runvil-agent/master/install.ps1)))">sh -c 'script="$(curl -fsSL https://raw.githubusercontent.com/cppalliance/runvil-agent/master/install.sh)" &amp;&amp; sh -c "$script"'</span>
            <button class="copy-mini copy-btn" type="button">Copy</button>
          </div>
        </div>
        <div class="pill-row mono">
          <span class="led-pill"><span class="led"></span>Cursor / Grok Build</span>
          <span class="led-pill"><span class="led"></span>Claude Code / Codex</span>
          <span class="led-pill"><span class="led"></span>Unsloth Local</span>
        </div>
      </div>

      <div class="explorer">
        <div class="etabs">
          <button class="ctab active" data-pane="hello" type="button">hello.md</button>
          <button class="ctab" data-pane="mcp" type="button">mcp.json</button>
          <button class="ctab" data-pane="replay" type="button">replay</button>
        </div>
        <div class="epane active" data-pane="hello">
          <pre class="mono"><span class="cm">---</span>
<span class="kw">name:</span> hello
<span class="kw">description:</span> Greet a caller using Markdown prose and Lua
<span class="kw">runvil:</span> <span class="num">0</span>
<span class="cm">---</span>

<span class="hd">## Greet</span>

Reply with a sharp one-line welcome.

<span class="cm">```lua</span>
<span class="kw">return</span> <span class="fn">models.infer</span>(prose .. <span class="str">"\n\nCaller: "</span> .. (args.text <span class="kw">or</span> <span class="str">"world"</span>))
<span class="cm">```</span></pre>
        </div>
        <div class="epane" data-pane="mcp">
          <pre class="mono"><span class="cm"># 1. Install localhost MCP daemon once</span>
<span class="kw">$</span> runvil service install

<span class="cm"># 2. Add to your harness MCP config</span>
{
  <span class="str">"mcpServers"</span>: {
    <span class="str">"runvil"</span>: { <span class="str">"url"</span>: <span class="str">"http://127.0.0.1:8190/mcp"</span> }
  }
}

<span class="ok">&gt; "Help me write a Runvil prompt and optimize it."</span></pre>
        </div>
        <div class="epane" data-pane="replay">
          <pre class="mono"><span class="kw">$</span> runvil brief.md --journal runs.db --stop-after Research
<span class="kw">$</span> runvil inspect <span class="num">1</span> --journal runs.db --usage --store

<span class="cm"># Edit Draft and prefix-replay without paying twice:</span>
<span class="kw">$</span> runvil replay <span class="num">1</span> --journal runs.db --until-before Draft
<span class="kw">$</span> runvil inspect <span class="num">2</span> --journal runs.db --diff <span class="num">1</span></pre>
        </div>
      </div>
    </div>
  </section>

  <section id="mcp" class="glass-sec">
    <div class="sec-label mono">01 // MCP HARNESS</div>
    <h2>Keep Cursor, Grok Build, Claude Code, or Codex.</h2>
    <p class="desc">Add the Runvil MCP server once and say <strong>"Help me write a Runvil prompt."</strong> Your agent sees <code class="mono">runvil_doc</code>, <code class="mono">runvil_check</code>, <code class="mono">runvil_run</code>, <code class="mono">runvil_inspect</code>, and <code class="mono">runvil_replay</code> - so it explores the docs, writes your prompt, debugs failures, and optimizes token spend in an autonomous loop.</p>
  </section>

  <section id="credentials" class="glass-sec">
    <div class="two">
      <div>
        <div class="sec-label mono">02 // CREDENTIALS &amp; LOCAL MODELS</div>
        <h2>Configure keys and local Unsloth models once.</h2>
        <p class="desc">Run <code class="mono accent-code">runvil login</code> to open the local browser console. Keys write directly to your OS Keyring and stay remembered everywhere - Anthropic, OpenAI (ChatGPT), Google Gemini, OpenRouter PKCE, <strong>Unsloth Studio</strong>, RunPod, and custom endpoints, plus reusable role bindings.</p>
      </div>
      <div class="shot"><img src="assets/credentials.png" alt="Runvil Credentials Console"></div>
    </div>
  </section>

  <section id="docs" class="glass-sec">
    <div class="two">
      <div class="shot"><img src="assets/docs-preview.png" alt="Runvil Self-Hosted Documentation Preview"></div>
      <div>
        <div class="sec-label mono">03 // SELF-HOSTED DOCS</div>
        <h2>Live, scoped help built into every binary.</h2>
        <p class="desc">Query exact language topics or Pack tools via <code class="mono accent-code">runvil doc</code>, <code class="mono accent-code">runvil --help-model</code>, or <code class="mono accent-code">runvil_doc</code> over MCP without flooding context.</p>
      </div>
    </div>
  </section>

  <section id="reference" class="glass-sec">
    <div class="shot forge-shot"><img src="assets/ribbon-forge.jpg" alt="Runvil Modern Robotic Forge"></div>
    <div class="sec-label mono">04 // REFERENCE DIRECTORY</div>
    <h2>Guides &amp; Rust API Crates</h2>
    <table class="ref-table">
      <thead>
        <tr><th>Documentation</th><th>Kind</th><th>Covers</th></tr>
      </thead>
      <tbody>
{ROWS}      </tbody>
    </table>
  </section>

  <footer class="mono">
    <span>runvil // BSL-1.0 // C++ Alliance</span>
    <a href="https://github.com/cppalliance/runvil-agent">github.com/cppalliance/runvil-agent</a>
  </footer>
</div>
<script src="landing.js"></script>
</body>
</html>
"##;

/// The non-empty `title` and `description` under `[book]` in the
/// `book.toml` at `path`.
fn book_text(path: &Path) -> Result<(String, String), String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("site: cannot read {}: {error}", path.display()))?;
    let config: toml::Value = toml::from_str(&text)
        .map_err(|error| format!("site: cannot parse {}: {error}", path.display()))?;
    let field = |key: &str| {
        config
            .get("book")
            .and_then(|book| book.get(key))
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| {
                format!(
                    "site: {} needs a non-empty `{key}` under `[book]` for its landing row",
                    path.display()
                )
            })
    };
    Ok((field("title")?, field("description")?))
}

/// `text` with the HTML special characters escaped.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
