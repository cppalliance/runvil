import tempfile
import unittest
from pathlib import Path

import build


class SiteBuildTests(unittest.TestCase):
    def _make_fake_tree(self, root: Path) -> tuple[Path, Path]:
        guide = root / "guide"
        (guide / "landing" / "assets").mkdir(parents=True)
        (guide / "landing" / "style.css").write_text("body { margin: 0; }\n", encoding="utf-8")
        for asset in ("hero-ribbon.jpg", "credentials.png", "docs-preview.png", "ribbon-forge.jpg"):
            (guide / "landing" / "assets" / asset).write_bytes(b"img")

        for slug, title, desc in (
            ("workshop", "Workshop Guide", "The desktop app"),
            ("language", "Language Guide", "Writing prompts"),
        ):
            bdir = guide / "books" / slug
            bdir.mkdir(parents=True)
            (bdir / "book.toml").write_text(
                f'[book]\ntitle = "{title}"\ndescription = "{desc}"\n',
                encoding="utf-8",
            )

        docs = root / "runvil-docs"
        (docs / "src" / "workshop").mkdir(parents=True)
        (docs / "src" / "language").mkdir(parents=True)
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
        return root, docs

    def test_books_only_build_produces_zero_js_and_valid_links(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root, docs = self._make_fake_tree(Path(tmp))
            out = root / "out"
            built = build.build_site(root, docs, None, out)
            self.assertEqual(built, out)

            landing_html = (out / "index.html").read_text(encoding="utf-8")
            self.assertNotIn("<script", landing_html.lower())
            self.assertIn("Workshop Guide", landing_html)
            self.assertIn("Language Guide", landing_html)
            self.assertIn("runvil-engine", landing_html)
            self.assertIn("assets/hero-ribbon.jpg", landing_html)
            self.assertIn("assets/ribbon-forge.jpg", landing_html)

            fanout_html = (out / "language" / "02-fanout.html").read_text(encoding="utf-8")
            self.assertNotIn("<script", fanout_html.lower())
            self.assertIn('id="fanout-in-one-call"', fanout_html)
            self.assertIn('<table class="doc-table">', fanout_html)

            self.assertTrue((out / "runvil-language-guide.md").is_file())
            self.assertTrue((out / "runvil-workshop-guide.md").is_file())

    def test_broken_anchor_fails_link_check(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root, docs = self._make_fake_tree(Path(tmp))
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


if __name__ == "__main__":
    unittest.main()
