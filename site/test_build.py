import tempfile
import unittest
from pathlib import Path

import build


class SiteBuildTests(unittest.TestCase):
    def _make_fake_tree(self, root: Path) -> tuple[Path, Path, Path, Path, Path, Path, Path]:
        guide = root / "site"
        (guide / "landing" / "assets").mkdir(parents=True)
        (guide / "landing" / "style.css").write_text("body { margin: 0; }\n", encoding="utf-8")
        for name in ("favicon.ico", "apple-touch-icon.png", "site.webmanifest"):
            (guide / "landing" / name).touch()
        for asset in (
            "suite-download-button.jpg",
            "suite-mobile-button.jpg",
            "teachpad-hero-ipad.jpg",
            "teachpad-ipad-tilted.jpg",
            "teachpad-download-button.jpg",
            "agent-window-tilted.jpg",
            "agent-download-button.jpg",
            "workshop-window-tilted.jpg",
            "workshop-download-button.jpg",
            "assistant-window-tilted.jpg",
            "assistant-download-button.jpg",
            "nexus-window-tilted.jpg",
            "nexus-visit-button.jpg",
        ):
            (guide / "landing" / "assets" / asset).write_bytes(b"img")

        (root / "install.ps1").write_text('$Repo = "cppalliance/runvil"\n', encoding="utf-8")
        (root / "install.sh").write_text('REPO="cppalliance/runvil"\n', encoding="utf-8")

        docs = root / "runvil-docs"
        (docs / "src" / "workshop").mkdir(parents=True)
        (docs / "src" / "language").mkdir(parents=True)
        (docs / "src" / "introduction.md").write_text(
            "# Introduction\n\nRead [Language](language/index.md).\n",
            encoding="utf-8",
        )
        (docs / "src" / "workshop" / "01-start.md").write_text(
            "# Start Here\n\nSee [Fanout](../language/02-fanout.html#fanout-in-one-call) or [Next](02-more.md).\n",
            encoding="utf-8",
        )
        (docs / "src" / "workshop" / "02-more.md").write_text(
            "# More Details\n\nBack to [Start](01-start.md#start-here).\n",
            encoding="utf-8",
        )
        (docs / "src" / "language" / "01-intro.md").write_text(
            "# What a prompt is\n\n```lua\nreturn prose\n```\n",
            encoding="utf-8",
        )
        (docs / "src" / "language" / "02-fanout.md").write_text(
            "# Fanout\n\n## Fanout in one call\n\n| Key | Value |\n|---|---|\n| `name` | `demo` |\n",
            encoding="utf-8",
        )

        agent = root / "runvil-agent"
        (agent / "docs" / "img").mkdir(parents=True)
        (agent / "docs" / "img" / "shot.png").write_bytes(b"png")
        (agent / "docs" / "model-card.md").write_text("# Model Card\n\n![Shot](img/shot.png)\n", encoding="utf-8")
        (agent / "docs" / "cli.md").write_text("# CLI Reference\n\nFlags.\n", encoding="utf-8")

        core = root / "runvil-core"
        (core / "docs" / "engine").mkdir(parents=True)
        (core / "docs" / "tools").mkdir(parents=True)
        (core / "docs" / "img").mkdir(parents=True)
        (core / "docs" / "img" / "arch.png").write_bytes(b"png")
        (core / "docs" / "language.md").write_text("# Spec\n\n![Arch](img/arch.png)\n", encoding="utf-8")
        (core / "docs" / "practices.md").write_text("# Practices\n\nStages.\n", encoding="utf-8")
        (core / "docs" / "engine" / "args.md").write_text("# `args`\n\nInput.\n", encoding="utf-8")
        (core / "docs" / "plugin-lexical.md").write_text("# `lexical`\n\nBM25.\n", encoding="utf-8")
        (core / "docs" / "tools" / "mcp-call_dynamic_tool.md").write_text("- Call MCP.\n", encoding="utf-8")

        pstd = root / "runvil-plugin-std"
        (pstd / "docs" / "tools").mkdir(parents=True)
        (pstd / "docs" / "tools" / "read.md").write_text("```lua\ntools.call('std/read', {})\n```\n", encoding="utf-8")

        pweb = root / "runvil-plugin-web"
        (pweb / "docs" / "tools").mkdir(parents=True)
        (pweb / "docs" / "tools" / "search.md").write_text("# Search\n\nWeb search.\n", encoding="utf-8")

        purls = root / "runvil-plugin-urls"
        (purls / "docs").mkdir(parents=True)
        (purls / "docs" / "plugin-urls.md").write_text("# urls\n\nRFC 3986.\n", encoding="utf-8")

        return root, docs, core, agent, pstd, pweb, purls

    def test_full_books_build_links_all_repos_with_zero_js(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root, docs, core, agent, pstd, pweb, purls = self._make_fake_tree(Path(tmp))
            out = root / "out"
            mcp = Path(tmp) / "runvil-plugin-mcp"
            (mcp / "docs").mkdir(parents=True)
            (mcp / "docs" / "plugin-mcp.md").write_text("# MCP\n\n![Tools](mcp.png)\n", encoding="utf-8")
            (mcp / "docs" / "mcp.png").write_bytes(b"tools")
            rag = Path(tmp) / "runvil-plugin-rag"
            rag_docs = rag / "crates" / "plugin-rag" / "docs"
            (rag_docs / "tools").mkdir(parents=True)
            (rag_docs / "plugin-rag.md").write_text(
                "# RAG\n\nUse `rag.context`. See [query](tools/query.md#retrieve).\n", encoding="utf-8"
            )
            (rag_docs / "tools" / "query.md").write_text(
                "# Retrieve\n\nFilter by ID. [Create](./create.md) a [collection](../plugin-rag.md).\n"
                "![Hits](hits.png)\n\n`[code](create.md)`\n",
                encoding="utf-8",
            )
            (rag_docs / "tools" / "create.md").write_text("# Create\n", encoding="utf-8")
            (rag_docs / "tools" / "hits.png").write_bytes(b"results")
            built = build.build_site(
                root,
                docs,
                core,
                out,
                agent_root=agent,
                plugin_std_root=pstd,
                plugin_web_root=pweb,
                plugin_urls_root=purls,
                plugin_mcp_root=mcp,
                plugin_rag_root=rag,
            )
            self.assertEqual(built, out)
            self.assertEqual((out / "reference" / "mcp.png").read_bytes(), b"tools")
            rag_page = (out / "reference" / "pack-rag.html").read_text(encoding="utf-8")
            self.assertIn("rag.context", rag_page)
            self.assertIn('href="rag-query.html#retrieve"', rag_page)
            query = (out / "reference" / "rag-query.html").read_text(encoding="utf-8")
            self.assertIn('href="rag-create.html">Create</a>', query)
            self.assertIn('href="pack-rag.html">collection</a>', query)
            self.assertIn("[code](create.md)", query)
            self.assertEqual((out / "reference" / "hits.png").read_bytes(), b"results")

            landing_html = (out / "index.html").read_text(encoding="utf-8")
            self.assertNotIn("API reference", landing_html)
            self.assertNotIn("Rust API", landing_html)
            self.assertFalse((out / "runvil-engine").exists())
            self.assertNotIn("<script src", landing_html.lower())
            self.assertEqual(landing_html.count('class="rv-copy-btn"'), 3)
            self.assertIn('rel="icon" href="favicon.ico"', landing_html)
            self.assertIn('property="og:url" content="https://runvil.org/"', landing_html)
            chapter = (out / "reference" / "std-read.html").read_text(encoding="utf-8")
            self.assertIn('rel="icon" href="../favicon.ico"', chapter)
            self.assertIn('property="og:url" content="https://runvil.org/reference/std-read.html"', chapter)
            for page in (landing_html, chapter):
                self.assertIn('property="og:image" content="https://runvil.org/social-preview.jpg"', page)
                self.assertIn('name="twitter:card" content="summary_large_image"', page)
            for expected in (
                "introduction.html",
                "language/index.html",
                "cli/index.html",
                "reference/index.html",
            ):
                self.assertIn(expected, landing_html)

            self.assertTrue((out / "cli" / "02-cli-reference.html").is_file())
            self.assertTrue((out / "cli" / "img" / "shot.png").is_file())
            self.assertTrue((out / "reference" / "engine-args.html").is_file())
            self.assertNotIn("inference.html", (out / "reference" / "index.html").read_text(encoding="utf-8"))
            self.assertTrue((out / "reference" / "img" / "arch.png").is_file())
            self.assertTrue((out / "reference" / "pack-urls.html").is_file())
            self.assertTrue((out / "reference" / "web-search.html").is_file())

            std_read = (out / "reference" / "std-read.html").read_text(encoding="utf-8")
            self.assertIn("<h1 id=\"stdread\"><code class=\"inline\">std/read</code></h1>", std_read)
            self.assertNotIn("<script", std_read.lower())
            self.assertIn("cppalliance/runvil", (out / "install.ps1").read_text(encoding="utf-8"))
            self.assertIn("cppalliance/runvil", (out / "install.sh").read_text(encoding="utf-8"))

    def test_rust_inference_links_in_reference_and_markdown(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root, docs, core, *_ = self._make_fake_tree(Path(tmp))
            (core / "docs" / "inference.md").write_text(
                "# One model turn\n\nSee [journal](../decisions/setup.md#resume) "
                "and [`chat`](../crates-client/examples/chat.rs).\n\n"
                "Back to [top](#one-model-turn). Keep `[literal](../inline.md)`.\n\n"
                "```rust\n// [literal](../example.md)\n```\n",
                encoding="utf-8",
            )
            out = build.build_site(root, docs, core, root / "out")
            overview = (out / "reference" / "index.html").read_text(encoding="utf-8")
            self.assertIn('href="inference.html">Rust Inference</a>', overview)
            page = (out / "reference" / "inference.html").read_text(encoding="utf-8")
            export = (out / "runvil-reference-guide.md").read_text(encoding="utf-8")
            self.assertEqual(export.count("# One model turn"), 1)
            for target in ("decisions/setup.md#resume", "crates-client/examples/chat.rs"):
                url = f"https://github.com/cppalliance/runvil-core/blob/master/{target}"
                self.assertIn(f'href="{url}"', page)
                self.assertIn(f"]({url})", export)
            self.assertIn('href="#one-model-turn"', page)
            for text in (page, export):
                self.assertIn("[literal](../inline.md)", text)
                self.assertIn("[literal](../example.md)", text)

    def test_core_chapter_rewrites_images_to_raw_urls(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root, docs, core, *_ = self._make_fake_tree(Path(tmp))
            (core / "docs" / "inference.md").write_text(
                "# Images\n\n"
                "![Diagram](../assets/diagram.png)\n\n"
                "![`runvil` flow](../assets/flow.png)\n\n"
                "[![Badge](../assets/badge.png)](../README.md)\n\n"
                "Keep `![literal](../pic.png)`.\n",
                encoding="utf-8",
            )
            out = build.build_site(root, docs, core, root / "out")
            page = (out / "reference" / "inference.html").read_text(encoding="utf-8")
            export = (out / "runvil-reference-guide.md").read_text(encoding="utf-8")
            for asset in ("assets/diagram.png", "assets/flow.png", "assets/badge.png"):
                raw_url = f"https://raw.githubusercontent.com/cppalliance/runvil-core/master/{asset}"
                self.assertIn(f'src="{raw_url}"', page)
                self.assertIn(f"]({raw_url})", export)
                self.assertNotIn(f"/blob/master/{asset}", page)
            readme_url = "https://github.com/cppalliance/runvil-core/blob/master/README.md"
            self.assertIn(f'href="{readme_url}"', page)
            self.assertIn(f"]({readme_url})", export)
            for text in (page, export):
                self.assertIn("![literal](../pic.png)", text)

            nested = Path(tmp) / "nested.md"
            nested.write_text("![up](../../outside.png) [up](../../outside.md)\n", encoding="utf-8")
            self.assertEqual(
                build.read_core_chapter(nested),
                "![up](../../outside.png) [up](../../outside.md)\n",
            )

    def test_core_chapter_preserves_multiline_inline_code_spans(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root, docs, core, *_ = self._make_fake_tree(Path(tmp))
            (core / "docs" / "inference.md").write_text(
                "# Spans\n\n"
                "Keep `multiline\n[literal](../inline.md) and ![img](../pic.png)` intact.\n\n"
                "- Item with `wrapped\n  [list-literal](../list.md)` code.\n"
                "- Stray ` backtick in one item\n"
                "- Next item links [setup](../decisions/setup.md) and `code`.\n\n"
                "> Quote with `wrapped\n"
                "> [quote-literal](../quote.md)` code.\n\n"
                "| Note | Link |\n"
                "|---|---|\n"
                "| stray ` tick | x |\n"
                "| [table-link](../decisions/table.md) | `ok` |\n\n"
                "![Wrapped\nalt](../assets/wrap.png)\n",
                encoding="utf-8",
            )
            out = build.build_site(root, docs, core, root / "out")
            page = (out / "reference" / "inference.html").read_text(encoding="utf-8")
            export = (out / "runvil-reference-guide.md").read_text(encoding="utf-8")
            for literal in (
                "[literal](../inline.md)",
                "![img](../pic.png)",
                "[list-literal](../list.md)",
                "[quote-literal](../quote.md)",
            ):
                self.assertIn(literal, page)
                self.assertIn(literal, export)
            for target in ("decisions/setup.md", "decisions/table.md"):
                url = f"https://github.com/cppalliance/runvil-core/blob/master/{target}"
                self.assertIn(f'href="{url}"', page)
                self.assertIn(f"]({url})", export)
            wrap_url = "https://raw.githubusercontent.com/cppalliance/runvil-core/master/assets/wrap.png"
            self.assertIn(f'src="{wrap_url}"', page)
            self.assertIn(f"]({wrap_url})", export)

    def test_unfenced_lines_matches_render_markdown_closing_fences(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root, docs, core, *_ = self._make_fake_tree(Path(tmp))
            (core / "docs" / "inference.md").write_text(
                "# Fences\n\n"
                "````rust\n"
                "// [inside-short](../short.md)\n"
                "```\n"
                "````rust\n"
                "~~~~\n"
                "// [still-inside](../still.md)\n"
                "   `````  \n\n"
                "After indented close: [setup](../decisions/setup.md).\n\n"
                "```inline``` and [after-inline](../decisions/inline.md).\n\n"
                "Paragraph with `wrapped\n"
                "```inline``` [inside-para](../para.md)` and [after-para](../decisions/para.md).\n\n"
                "- Item with `wrapped\n"
                "  ---\n"
                "  > [inside-list](../list-bq.md)` and [after-list](../decisions/list.md).\n\n"
                "Paragraph with `wrapped\n"
                "  > [inside-para-bq](../para-bq.md)` and [after-para-bq](../decisions/para-bq.md).\n",
                encoding="utf-8",
            )
            out = build.build_site(root, docs, core, root / "out")
            page = (out / "reference" / "inference.html").read_text(encoding="utf-8")
            export = (out / "runvil-reference-guide.md").read_text(encoding="utf-8")
            for literal in (
                "[inside-short](../short.md)",
                "[still-inside](../still.md)",
                "[inside-para](../para.md)",
                "[inside-list](../list-bq.md)",
                "[inside-para-bq](../para-bq.md)",
            ):
                self.assertIn(literal, page)
                self.assertIn(literal, export)
            for target in (
                "decisions/setup.md",
                "decisions/inline.md",
                "decisions/para.md",
                "decisions/list.md",
                "decisions/para-bq.md",
            ):
                url = f"https://github.com/cppalliance/runvil-core/blob/master/{target}"
                self.assertIn(f'href="{url}"', page)
                self.assertIn(f"]({url})", export)

    def test_broken_anchor_fails_link_check(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root, docs, *_ = self._make_fake_tree(Path(tmp))
            (docs / "src" / "language" / "01-intro.md").write_text(
                "# Intro\n\nBroken [link](02-fanout.md#does-not-exist).\n",
                encoding="utf-8",
            )
            with self.assertRaises(RuntimeError) as ctx:
                build.build_site(root, docs, None, root / "out")
            self.assertIn("missing anchor #does-not-exist", str(ctx.exception))

    def test_slugify_preserves_underscores_in_identifiers(self) -> None:
        self.assertEqual(build.slugify("Giving `_G` a metatable"), "giving-_g-a-metatable")
        self.assertEqual(
            build.slugify("Reading sections with `prompt.section` and `prompt.section_or`"),
            "reading-sections-with-promptsection-and-promptsection_or",
        )

    def test_quadruple_fence_keeps_nested_lua_fence_intact(self) -> None:
        md = "````markdown\n---\nname: x\n---\n\n```lua\nreturn prose\n```\n````\n"
        rendered, _ = build.render_markdown(md)
        self.assertEqual(rendered.count('<div class="code-block">'), 1)
        self.assertIn('<span class="kw">return</span>', rendered)

    def test_missing_introduction_omits_tab_and_copies_book_assets_with_images_and_queries(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root, docs, *_ = self._make_fake_tree(Path(tmp))
            (docs / "src" / "introduction.md").unlink()
            (docs / "src" / "language" / "img").mkdir()
            (docs / "src" / "language" / "img" / "flow.png").write_bytes(b"png")
            (docs / "src" / "language" / "01-intro.md").write_text(
                "# What a prompt is\n\n![`runvil` flow](img/flow.png)\n\nSee [Fanout](02-fanout.md?tab=1#fanout-in-one-call).\n",
                encoding="utf-8",
            )
            out = root / "out"
            build.build_site(root, docs, None, out)

            intro_html = (out / "language" / "01-intro.html").read_text(encoding="utf-8")
            self.assertNotIn("introduction.html", intro_html)
            self.assertIn('<img src="img/flow.png" alt="runvil flow">', intro_html)
            self.assertIn('href="02-fanout.html?tab=1#fanout-in-one-call"', intro_html)
            self.assertTrue((out / "language" / "img" / "flow.png").is_file())

    def test_landing_install_blocks_and_installer_scripts(self) -> None:
        repo_root = Path(__file__).resolve().parent.parent
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "out"
            rc = build.main(["--landing-only", "--out", str(out)])
            self.assertEqual(rc, 0)

            for script in ("install.ps1", "install.sh"):
                copied = out / script
                self.assertTrue(copied.is_file(), f"missing {script} in built site")
                text = copied.read_text(encoding="utf-8")
                self.assertIn("cppalliance/runvil", text)
                self.assertNotIn("cppalliance/runvil-agent", text)
                self.assertEqual(text, (repo_root / script).read_text(encoding="utf-8"))

            landing_html = (out / "index.html").read_text(encoding="utf-8")
            self.assertEqual(landing_html.count('class="rv-copy-btn"'), 3)
            self.assertIn("5000", landing_html)
            self.assertIn('id="suite-dl-link"', landing_html)
            for asset in (
                "Runvil-Suite-Nightly_x64-setup.exe",
                "Runvil-Suite-Nightly_aarch64-setup.dmg",
                "Runvil-Suite-Nightly_x64-setup.dmg",
                "Runvil-Suite-Nightly_amd64-setup.run",
                "Runvil-Suite-Nightly_aarch64-setup.run",
            ):
                self.assertIn(asset, landing_html)
            self.assertIn('src="assets/suite-download-button.jpg"', landing_html)
            for removed_btn in (
                "workshop-download-button.jpg",
                "assistant-download-button.jpg",
                "teachpad-download-button.jpg",
                "agent-download-button.jpg",
            ):
                self.assertNotIn(removed_btn, landing_html)
            for expected in (
                "Windows &middot; PowerShell",
                "macOS &middot; zsh",
                "Linux &middot; bash",
                '<code class="language-powershell">irm https://runvil.org/install.ps1 | iex</code>',
                '<code class="language-zsh">curl -fsSL https://runvil.org/install.sh | sh</code>',
                '<code class="language-bash">curl -fsSL https://runvil.org/install.sh | sh</code>',
            ):
                self.assertIn(expected, landing_html)

            for dead_tag in (
                "workshop-nightly",
                "assistant-nightly",
                "agent-nightly",
                "teachpad-nightly",
            ):
                self.assertNotIn(dead_tag, landing_html)

    def test_build_site_reads_runvil_core_help_layout(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root, docs, _, _, _, _, _ = self._make_fake_tree(Path(tmp))
            (docs / "src" / "introduction.md").write_text(
                "# Introduction\n\nSee [Models](reference/inference.md).\n",
                encoding="utf-8",
            )
            core = Path(tmp) / "core-help"
            (core / "help" / "agent").mkdir(parents=True)
            (core / "help" / "manual").mkdir(parents=True)
            (core / "help" / "guide").mkdir(parents=True)
            (core / "help" / "reference").mkdir(parents=True)
            (core / "help" / "plugins" / "std" / "tools").mkdir(parents=True)

            (core / "help" / "agent" / "cli.md").write_text(
                "---\nsummary: CLI flags\n---\n## Run a prompt\n\nUse `runvil`.\n",
                encoding="utf-8",
            )
            (core / "help" / "manual" / "index.md").write_text(
                "---\nsummary: Spec\n---\n# Prompt Language\n\nRules.\n",
                encoding="utf-8",
            )
            (core / "help" / "guide" / "practices.md").write_text(
                "---\nsummary: Guide\n---\n# Best Practices\n\nTips.\n",
                encoding="utf-8",
            )
            (core / "help" / "reference" / "models.md").write_text(
                "---\nsummary: Select a model\n---\n# `models`\n\nInference details.\n",
                encoding="utf-8",
            )
            (core / "help" / "plugins" / "std" / "index.md").write_text(
                "---\nsummary: Files\n---\n# File operations\n\nStandard pack.\n",
                encoding="utf-8",
            )
            (core / "help" / "plugins" / "std" / "tools" / "read.md").write_text(
                "---\nsummary: Read file\n---\nRead bytes.\n",
                encoding="utf-8",
            )

            out = root / "out"
            build.build_site(root, docs, core, out)

            cli_html = (out / "cli" / "02-cli-reference.html").read_text(encoding="utf-8")
            self.assertNotIn("summary: CLI flags", cli_html)
            self.assertIn("CLI, Auth &amp; MCP Reference", cli_html)
            inf_html = (out / "reference" / "inference.html").read_text(encoding="utf-8")
            self.assertNotIn("summary: Select a model", inf_html)
            self.assertIn("Inference details.", inf_html)
            self.assertTrue((out / "reference" / "engine-models.html").is_file())
            self.assertTrue((out / "reference" / "pack-std.html").is_file())
            self.assertTrue((out / "reference" / "std-read.html").is_file())


if __name__ == "__main__":
    unittest.main()
