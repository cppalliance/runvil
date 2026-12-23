#!/usr/bin/env python3
"""Zero-JS Amber & Steel static site generator for runvil.org.

Builds:
  - Target landing page at `<out>/index.html` with unrolled, alternating-side
    feature rows and zero JavaScript.
  - Focused Card Reader HTML books under `<out>/<book>/` from `RUNVIL_DOCS`,
    plus single-file Markdown exports `<out>/runvil-<book>-guide.md`.
  - Unless `--books-only` is passed, rustdoc API sites under `<out>/<crate>/`
    by running `cargo doc` inside `RUNVIL_CORE`.
  - Strict verification of every relative `href`, `#anchor`, and `src` asset.
"""

from __future__ import annotations

import argparse
import html
import os
import re
import shutil
import subprocess
import sys
import tomllib
from dataclasses import dataclass
from pathlib import Path

DOCS_VAR = "RUNVIL_DOCS"
CORE_VAR = "RUNVIL_CORE"

BOOKS: tuple[tuple[str, str], ...] = (
    ("workshop", "The Workshop"),
    ("language", "The Prompt Language"),
)

RUSTDOC_SITES: tuple[tuple[str, str, str], ...] = (
    ("runvil-engine", "runvil-engine", "The Engine: parsing and running prompts"),
    ("runvil", "runvil", "The one crate a Host depends on to run prompts"),
    ("harness-client", "harness-client", "Model calls through the Gateway or direct providers"),
    ("runvil-client", "runvil-client", "Chat completions for any server, and finding a Gateway"),
    ("plugin-mcp", "plugin-mcp", "Tools from remote MCP servers"),
)

IGNORED_PREFIXES = ("http:", "https:", "mailto:")

LUA_KEYWORDS = frozenset({
    "and", "break", "do", "else", "elseif", "end", "false", "for",
    "function", "goto", "if", "in", "local", "nil", "not", "or",
    "repeat", "return", "then", "true", "until", "while",
})

LUA_BUILTINS = frozenset({
    "args", "assert", "call", "error", "execute", "ipairs", "item",
    "json", "jump", "log", "markdown", "messages", "models", "pairs",
    "pcall", "print", "prompt", "prose", "require", "store", "string",
    "sys", "table", "tasks", "tools", "tostring", "tonumber", "type",
    "untrusted", "var", "xpcall",
})


@dataclass(frozen=True)
class Chapter:
    file_name: str
    html_name: str
    title: str
    raw_markdown: str


@dataclass(frozen=True)
class BookMeta:
    slug: str
    part_title: str
    title: str
    description: str
    chapters: list[Chapter]


def slugify(text: str) -> str:
    text = re.sub(r"`([^`]*)`", r"\1", text)
    text = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", text)
    s = text.strip().lower()
    s = re.sub(r"[^a-z0-9_\s-]", "", s)
    s = re.sub(r"\s+", "-", s)
    return s or "section"


def rewrite_href(href: str) -> str:
    if href.startswith(("http://", "https://", "mailto:", "#")):
        return href
    if "#" in href:
        path_part, frag = href.split("#", 1)
        if path_part.endswith(".md"):
            path_part = path_part[:-3] + ".html"
        return f"{path_part}#{frag}" if path_part else f"#{frag}"
    if href.endswith(".md"):
        return href[:-3] + ".html"
    return href


def highlight_lua(code: str) -> str:
    out: list[str] = []
    i = 0
    n = len(code)
    while i < n:
        ch = code[i]
        # Line comment
        if code.startswith("--", i):
            end = code.find("\n", i)
            if end == -1:
                end = n
            out.append(f'<span class="cm">{html.escape(code[i:end])}</span>')
            i = end
            continue
        # Quoted string
        if ch in ("'", '"'):
            q = ch
            j = i + 1
            while j < n:
                if code[j] == "\\" and j + 1 < n:
                    j += 2
                    continue
                if code[j] == q:
                    j += 1
                    break
                j += 1
            out.append(f'<span class="str">{html.escape(code[i:j])}</span>')
            i = j
            continue
        # Number
        if ch.isdigit() and (i == 0 or not (code[i - 1].isalnum() or code[i - 1] == "_")):
            j = i
            while j < n and (code[j].isdigit() or code[j] in ".xXaAbBcCdDeEfF_"):
                j += 1
            out.append(f'<span class="num">{html.escape(code[i:j])}</span>')
            i = j
            continue
        # Identifier / keyword / builtin
        if ch.isalpha() or ch == "_":
            j = i + 1
            while j < n and (code[j].isalnum() or code[j] == "_"):
                j += 1
            word = code[i:j]
            if word in LUA_KEYWORDS:
                out.append(f'<span class="kw">{html.escape(word)}</span>')
            elif word in LUA_BUILTINS:
                out.append(f'<span class="fn">{html.escape(word)}</span>')
            else:
                out.append(html.escape(word))
            i = j
            continue
        out.append(html.escape(ch))
        i += 1
    return "".join(out)


def highlight_markdown_prompt(code: str) -> str:
    lines = code.splitlines(keepends=True)
    out: list[str] = []
    in_fm = False
    in_lua = False
    for idx, line in enumerate(lines):
        stripped = line.rstrip("\r\n")
        eol = line[len(stripped):]
        if idx == 0 and stripped == "---":
            in_fm = True
            out.append(f'<span class="cm">---</span>{eol}')
            continue
        if in_fm:
            if stripped == "---":
                in_fm = False
                out.append(f'<span class="cm">---</span>{eol}')
            elif ":" in stripped and not stripped.startswith((" ", "-", "#")):
                k, rest = stripped.split(":", 1)
                out.append(f'<span class="kw">{html.escape(k)}:</span>{html.escape(rest)}{eol}')
            else:
                out.append(html.escape(line))
            continue
        if stripped.startswith("```lua"):
            in_lua = True
            out.append(f'<span class="cm">{html.escape(stripped)}</span>{eol}')
            continue
        if in_lua:
            if stripped == "```":
                in_lua = False
                out.append(f'<span class="cm">```</span>{eol}')
            else:
                out.append(highlight_lua(stripped) + eol)
            continue
        if stripped.startswith("#"):
            out.append(f'<span class="hd">{html.escape(stripped)}</span>{eol}')
        else:
            out.append(html.escape(line))
    return "".join(out)


def highlight_code(code: str, lang: str) -> str:
    lang_word = lang.strip().split()[0].lower() if lang.strip() else ""
    if lang_word == "lua":
        return highlight_lua(code)
    if lang_word in ("markdown", "md"):
        return highlight_markdown_prompt(code)
    if lang_word in ("sh", "bash", "shell", "zsh"):
        out: list[str] = []
        for line in code.splitlines(keepends=True):
            stripped = line.lstrip()
            if stripped.startswith("#"):
                out.append(f'<span class="cm">{html.escape(line)}</span>')
            elif stripped.startswith("$ "):
                lead = line[: len(line) - len(stripped)]
                out.append(f'{lead}<span class="kw">$</span> {html.escape(stripped[2:])}')
            else:
                out.append(html.escape(line))
        return "".join(out)
    return html.escape(code)


def render_inline(text: str) -> str:
    # Protect inline code spans first (supports ``...`` and `...`)
    code_slots: list[str] = []

    def stash_code(m: re.Match[str]) -> str:
        idx = len(code_slots)
        code_slots.append(f'<code class="inline">{html.escape(m.group(2))}</code>')
        return f"\x00CODE{idx}\x00"

    text = re.sub(r"(`+)(.+?)\1", stash_code, text)

    # Protect links [label](url)
    link_slots: list[str] = []

    def stash_link(m: re.Match[str]) -> str:
        label_raw = m.group(1)
        href = rewrite_href(m.group(2).strip())
        # Render inline emphasis inside link label, keeping any stashed CODE tokens
        label = render_emphasis(html.escape(label_raw))
        for i, c in enumerate(code_slots):
            label = label.replace(f"\x00CODE{i}\x00", c)
        idx = len(link_slots)
        link_slots.append(f'<a href="{html.escape(href, quote=True)}">{label}</a>')
        return f"\x00LINK{idx}\x00"

    # Match [label](url) where label may contain stashed tokens or single-level brackets
    text = re.sub(r"\[([^\[\]]+)\]\(([^()\s]+(?:\([^()]*\)[^()\s]*)*)\)", stash_link, text)

    escaped = html.escape(text)
    escaped = render_emphasis(escaped)

    for i, lnk in enumerate(link_slots):
        escaped = escaped.replace(f"\x00LINK{i}\x00", lnk)
    for i, c in enumerate(code_slots):
        escaped = escaped.replace(f"\x00CODE{i}\x00", c)
    return escaped


def render_emphasis(escaped: str) -> str:
    escaped = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", escaped)
    escaped = re.sub(r"(?<![A-Za-z0-9_])\*([^*]+?)\*(?![A-Za-z0-9_])", r"<em>\1</em>", escaped)
    return escaped


def split_table_row(line: str) -> list[str]:
    s = line.strip()
    if s.startswith("|"):
        s = s[1:]
    if s.endswith("|"):
        s = s[:-1]
    cells: list[str] = []
    cur: list[str] = []
    in_code = False
    i = 0
    while i < len(s):
        ch = s[i]
        if ch == "\\" and i + 1 < len(s) and s[i + 1] == "|":
            cur.append("|")
            i += 2
            continue
        if ch == "`":
            in_code = not in_code
            cur.append(ch)
        elif ch == "|" and not in_code:
            cells.append("".join(cur).strip())
            cur = []
        else:
            cur.append(ch)
        i += 1
    cells.append("".join(cur).strip())
    return cells


def is_table_sep(line: str) -> bool:
    s = line.strip()
    if "|" not in s:
        return False
    cells = split_table_row(s)
    return bool(cells) and all(re.fullmatch(r":?-{3,}:?", c.strip()) for c in cells if c.strip() != "")


def render_markdown(md: str) -> tuple[str, list[tuple[int, str, str]]]:
    """Render Markdown to HTML and return `(html_body, headings)`."""
    lines = md.lstrip("\ufeff").splitlines()
    n = len(lines)
    i = 0
    parts: list[str] = []
    headings: list[tuple[int, str, str]] = []
    seen_slugs: dict[str, int] = {}

    def next_slug(raw_title: str) -> str:
        base = slugify(raw_title)
        count = seen_slugs.get(base, 0)
        seen_slugs[base] = count + 1
        return base if count == 0 else f"{base}-{count}"

    while i < n:
        line = lines[i]
        stripped = line.strip()

        if not stripped:
            i += 1
            continue

        # Fenced code block (``` or ```` or ~~~)
        m_fence = re.match(r"^(`{3,}|~{3,})(.*)$", line)
        if m_fence:
            fence_str = m_fence.group(1)
            fchar, flen = fence_str[0], len(fence_str)
            lang = m_fence.group(2).strip()
            code_lines: list[str] = []
            i += 1
            while i < n:
                cand = lines[i]
                cand_s = cand.strip()
                if len(cand_s) >= flen and all(c == fchar for c in cand_s):
                    i += 1
                    break
                code_lines.append(cand)
                i += 1
            code_text = "\n".join(code_lines)
            label = lang.split()[0] if lang else "text"
            highlighted = highlight_code(code_text, lang)
            parts.append(
                f'<div class="code-block">'
                f'<div class="code-bar mono"><span>{html.escape(label)}</span></div>'
                f'<pre class="mono">{highlighted}</pre>'
                f"</div>"
            )
            continue

        # Heading
        m_h = re.match(r"^(#{1,6})\s+(.+?)\s*$", line)
        if m_h:
            level = len(m_h.group(1))
            raw_title = m_h.group(2)
            slug = next_slug(raw_title)
            headings.append((level, slug, raw_title))
            parts.append(
                f'<h{level} id="{html.escape(slug, quote=True)}">'
                f'{render_inline(raw_title)}'
                f"</h{level}>"
            )
            i += 1
            continue

        # Horizontal rule
        if re.fullmatch(r"(-{3,}|\*{3,}|_{3,})", stripped):
            parts.append("<hr>")
            i += 1
            continue

        # Table (header + separator + rows)
        if "|" in line and i + 1 < n and is_table_sep(lines[i + 1]):
            headers = split_table_row(line)
            i += 2
            rows_html: list[str] = []
            while i < n and lines[i].strip() and "|" in lines[i]:
                cells = split_table_row(lines[i])
                tds = "".join(f"<td>{render_inline(c)}</td>" for c in cells)
                rows_html.append(f"<tr>{tds}</tr>")
                i += 1
            ths = "".join(f"<th>{render_inline(h)}</th>" for h in headers)
            parts.append(
                '<div class="table-wrap"><table class="doc-table">'
                f"<thead><tr>{ths}</tr></thead>"
                f'<tbody>{"".join(rows_html)}</tbody>'
                "</table></div>"
            )
            continue

        # Blockquote
        if line.lstrip().startswith(">"):
            bq_lines: list[str] = []
            while i < n and lines[i].lstrip().startswith(">"):
                bq_lines.append(re.sub(r"^\s*>\s?", "", lines[i]))
                i += 1
            parts.append(f'<blockquote class="callout">{render_inline(" ".join(bq_lines))}</blockquote>')
            continue

        # Unordered list
        if re.match(r"^\s*[-*]\s+", line):
            items: list[str] = []
            while i < n and re.match(r"^\s*[-*]\s+", lines[i]):
                item_lines = [re.sub(r"^\s*[-*]\s+", "", lines[i])]
                i += 1
                while i < n and lines[i].strip() and not re.match(r"^\s*([-*]|\d+\.)\s+", lines[i]) and not re.match(r"^(#{1,6}\s|`{3,}|~{3,}|>)", lines[i]):
                    item_lines.append(lines[i].strip())
                    i += 1
                items.append(f'<li>{render_inline(" ".join(item_lines))}</li>')
            parts.append(f'<ul class="doc-list">{"".join(items)}</ul>')
            continue

        # Ordered list
        if re.match(r"^\s*\d+\.\s+", line):
            items = []
            while i < n and re.match(r"^\s*\d+\.\s+", lines[i]):
                item_lines = [re.sub(r"^\s*\d+\.\s+", "", lines[i])]
                i += 1
                while i < n and lines[i].strip() and not re.match(r"^\s*([-*]|\d+\.)\s+", lines[i]) and not re.match(r"^(#{1,6}\s|`{3,}|~{3,}|>)", lines[i]):
                    item_lines.append(lines[i].strip())
                    i += 1
                items.append(f'<li>{render_inline(" ".join(item_lines))}</li>')
            parts.append(f'<ol class="doc-list">{"".join(items)}</ol>')
            continue

        # Paragraph
        para_lines = [stripped]
        i += 1
        while i < n:
            nxt = lines[i]
            nxt_s = nxt.strip()
            if (
                not nxt_s
                or re.match(r"^(#{1,6}\s|`{3,}|~{3,}|>|\s*[-*]\s+|\s*\d+\.\s+)", nxt)
                or re.fullmatch(r"(-{3,}|\*{3,}|_{3,})", nxt_s)
                or ("|" in nxt and i + 1 < n and is_table_sep(lines[i + 1]))
            ):
                break
            para_lines.append(nxt_s)
            i += 1
        parts.append(f'<p>{render_inline(" ".join(para_lines))}</p>')

    return "\n".join(parts), headings


def checkout_root(var: str, repo_name: str, value: str | None) -> Path:
    help_msg = f"set {var} to the root of a {repo_name} checkout"
    if not value or not value.strip():
        raise RuntimeError(f"site: {var} is not set; {help_msg}")
    root = Path(value).resolve()
    if not root.is_dir():
        raise RuntimeError(f"site: {var} names {root}, which is not a directory; {help_msg}")
    return root


def read_book_meta(guide_dir: Path, docs_src: Path, slug: str, part_title: str) -> BookMeta:
    toml_path = guide_dir / "books" / slug / "book.toml"
    with toml_path.open("rb") as f:
        cfg = tomllib.load(f)
    book_tbl = cfg.get("book", {})
    title = str(book_tbl.get("title", "")).strip()
    description = str(book_tbl.get("description", "")).strip()
    if not title or not description:
        raise RuntimeError(f"site: {toml_path} needs non-empty `title` and `description` under `[book]`")

    set_dir = docs_src / slug
    if not set_dir.is_dir():
        raise RuntimeError(f"site: missing docs folder {set_dir}")

    chapters: list[Chapter] = []
    for p in sorted(set_dir.iterdir(), key=lambda x: x.name):
        if p.is_file() and p.suffix.lower() == ".md" and p.name.lower() != "index.md":
            raw = p.read_text(encoding="utf-8")
            h1 = None
            for line in raw.lstrip("\ufeff").splitlines():
                if line.startswith("# "):
                    cand = line[2:].strip()
                    if cand:
                        h1 = cand
                        break
            if not h1:
                raise RuntimeError(f"site: no H1 title in {p}")
            chapters.append(
                Chapter(
                    file_name=p.name,
                    html_name=p.stem + ".html",
                    title=h1,
                    raw_markdown=raw,
                )
            )
    if not chapters:
        raise RuntimeError(f"site: no chapters found in {set_dir}")
    return BookMeta(slug=slug, part_title=part_title, title=title, description=description, chapters=chapters)


def render_book_sidebar(book: BookMeta, active_html: str) -> str:
    links = [
        f'<a class="sb-link{" active" if active_html == "index.html" else ""}" href="index.html">Overview</a>'
    ]
    for ch in book.chapters:
        cls = "sb-link active" if ch.html_name == active_html else "sb-link"
        links.append(f'<a class="{cls}" href="{html.escape(ch.html_name)}">{html.escape(ch.title)}</a>')
    return (
        '<aside class="doc-sidebar">'
        f'<div class="sb-head">{html.escape(book.part_title)}</div>'
        + "".join(links)
        + "</aside>"
    )


def render_doc_shell(
    page_title: str,
    book: BookMeta,
    all_books: list[BookMeta],
    active_html: str,
    article_html: str,
) -> str:
    book_links = []
    for b in all_books:
        cls = "btab active" if b.slug == book.slug else "btab"
        book_links.append(f'<a class="{cls}" href="../{html.escape(b.slug)}/index.html">{html.escape(b.title)}</a>')
    sidebar = render_book_sidebar(book, active_html)
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(page_title)} - Runvil</title>
<link rel="stylesheet" href="../style.css">
</head>
<body class="doc-page">
<header class="doc-nav">
  <div class="doc-nav-left">
    <a class="brand mono" href="../index.html"><span class="led"></span><span>runvil</span></a>
    <nav class="doc-book-links">{"".join(book_links)}</nav>
  </div>
  <a class="mono nav-back" href="../index.html">&larr; All docs</a>
</header>
<div class="doc-grid">
  {sidebar}
  <main class="doc-main">
    <article class="article-card prose">
      {article_html}
    </article>
  </main>
</div>
</body>
</html>
"""


def write_book(out_site: Path, book: BookMeta, all_books: list[BookMeta]) -> None:
    book_out = out_site / book.slug
    book_out.mkdir(parents=True, exist_ok=True)

    # Overview index.html
    cards = []
    for idx, ch in enumerate(book.chapters, 1):
        cards.append(
            f'<a class="chapter-row" href="{html.escape(ch.html_name)}">'
            f'<span class="mono chapter-num">{idx:02d}</span>'
            f'<span class="chapter-title">{html.escape(ch.title)}</span>'
            "</a>"
        )
    overview_article = (
        f'<div class="crumb mono">{html.escape(book.title)} / <span>Overview</span></div>'
        f"<h1>{html.escape(book.part_title)}</h1>"
        f"<p>{html.escape(book.description)}</p>"
        f'<div class="chapter-list">{"".join(cards)}</div>'
    )
    (book_out / "index.html").write_text(
        render_doc_shell(book.title, book, all_books, "index.html", overview_article),
        encoding="utf-8",
    )

    # Individual chapter HTML files
    for idx, ch in enumerate(book.chapters):
        body_html, _ = render_markdown(ch.raw_markdown)
        prev_card = (
            f'<a class="pn-card" href="{html.escape(book.chapters[idx - 1].html_name)}">'
            f'<small>&larr; Previous</small><span>{html.escape(book.chapters[idx - 1].title)}</span></a>'
            if idx > 0
            else "<div></div>"
        )
        next_card = (
            f'<a class="pn-card pn-next" href="{html.escape(book.chapters[idx + 1].html_name)}">'
            f'<small>Next &rarr;</small><span>{html.escape(book.chapters[idx + 1].title)}</span></a>'
            if idx + 1 < len(book.chapters)
            else "<div></div>"
        )
        article = (
            f'<div class="crumb mono">{html.escape(book.title)} / <span>{html.escape(ch.title)}</span></div>'
            + body_html
            + f'<nav class="prev-next">{prev_card}{next_card}</nav>'
        )
        (book_out / ch.html_name).write_text(
            render_doc_shell(ch.title, book, all_books, ch.html_name, article),
            encoding="utf-8",
        )

    # Single-file Markdown export
    export_parts = [f"# {book.part_title}"]
    for ch in book.chapters:
        export_parts.append("\n---\n\n" + ch.raw_markdown.rstrip())
    (out_site / f"runvil-{book.slug}-guide.md").write_text(
        "\n".join(export_parts) + "\n", encoding="utf-8"
    )


def render_landing_page(books: list[BookMeta]) -> str:
    rows: list[str] = []
    for folder, krate, covers in RUSTDOC_SITES:
        rows.append(
            f'<tr><td><a class="mono" href="{html.escape(folder)}/index.html">{html.escape(krate)}</a></td>'
            f'<td class="kind-cell">API reference</td>'
            f'<td class="covers-cell">{html.escape(covers)}</td></tr>'
        )
    for b in books:
        rows.append(
            f'<tr><td><a href="{html.escape(b.slug)}/index.html">{html.escape(b.title)}</a></td>'
            f'<td class="kind-cell">Guide</td>'
            f'<td class="covers-cell">{html.escape(b.description)}</td></tr>'
        )
    rows_html = "\n".join(rows)

    hello_code = highlight_markdown_prompt(
        "---\n"
        "name: hello\n"
        "description: Greet a caller using Markdown prose and Lua\n"
        "runvil: 0\n"
        "---\n\n"
        "## Greet\n\n"
        "Reply with a sharp one-line welcome.\n\n"
        "```lua\n"
        'return models.infer(prose .. "\\n\\nCaller: "\n'
        '  .. (args.text or "world"))\n'
        "```\n"
    )
    hello_run = highlight_code(
        "$ runvil hello.md --check --error-format json\n"
        '$ runvil hello.md --model anthropic/claude-sonnet-4-6 --input "Ada"\n',
        "sh",
    )
    mcp_code = highlight_code(
        "# 1. Install the localhost MCP daemon once\n"
        "$ runvil service install\n\n"
        "# 2. Add one block to Cursor, Grok Build, Claude Code, or Codex:\n"
        '{\n  "mcpServers": {\n    "runvil": { "url": "http://127.0.0.1:8190/mcp" }\n  }\n}\n',
        "sh",
    )
    replay_code = highlight_code(
        "# Pause after Research and inspect store + token spend\n"
        "$ runvil brief.md --journal runs.db --stop-after Research\n"
        "$ runvil inspect 1 --journal runs.db --usage --store\n\n"
        "# Edit Draft, then prefix-replay without re-running Research\n"
        "$ runvil replay 1 --journal runs.db --until-before Draft\n"
        "$ runvil inspect 2 --journal runs.db --diff 1\n",
        "sh",
    )

    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Runvil - Deterministic Prompting Engine</title>
<link rel="stylesheet" href="style.css">
</head>
<body>
<div class="wrap">
  <header class="topbar">
    <div class="brand mono"><span class="led"></span><span>runvil</span><span class="brand-sub">/ deterministic prompting engine</span></div>
    <nav class="mono">
      <a href="#hello">hello</a>
      <a href="#mcp">mcp</a>
      <a href="#replay">replay</a>
      <a href="#credentials">credentials</a>
      <a href="#docs">docs</a>
      <a href="#reference">reference</a>
      <a class="nav-accent" href="https://github.com/cppalliance/runvil-agent">github &rarr;</a>
    </nav>
  </header>

  <section class="hero-card">
    <img src="assets/hero-ribbon.jpg" alt="Runvil - Deterministic Prompting Engine">
    <div class="hero-intro">
      <div class="status-pill mono"><span class="led"></span> Markdown + Lua 5.5 &middot; SQLite Replay &middot; Built-in MCP</div>
      <h1>Deterministic prompt engineering for humans &amp; coding agents.</h1>
      <p class="lead">
        Stop hoping a wall of prose follows instructions on the fifth turn. Runvil pairs Markdown prose with sandboxed Lua 5.5 so multi-step prompts execute with repeatable control flow, parallel fan-out, time-travel replay, and hard per-section token accounting.
      </p>
      <div class="install-grid">
        <div class="install-card">
          <div class="install-label mono">macOS &amp; Linux (x86_64 / arm64)</div>
          <pre class="mono install-pre">sh -c 'script="$(curl -fsSL https://raw.githubusercontent.com/cppalliance/runvil-agent/master/install.sh)" &amp;&amp; sh -c "$script"'</pre>
        </div>
        <div class="install-card">
          <div class="install-label mono">Windows PowerShell (x86_64 / arm64)</div>
          <pre class="mono install-pre">&amp; ([scriptblock]::Create((irm https://raw.githubusercontent.com/cppalliance/runvil-agent/master/install.ps1)))</pre>
        </div>
      </div>
      <div class="pill-row mono">
        <span class="led-pill"><span class="led"></span>Cursor &amp; Grok Build</span>
        <span class="led-pill"><span class="led"></span>Claude Code &amp; Codex</span>
        <span class="led-pill"><span class="led"></span>Unsloth Local &amp; Frontier APIs</span>
      </div>
    </div>
  </section>

  <!-- Row 1: Prose Left | Code Right -->
  <section id="hello" class="glass-sec">
    <div class="two">
      <div>
        <div class="sec-label mono">01 // HELLO WORLD IN 15 LINES</div>
        <h2>Markdown you can read. Lua you can trust.</h2>
        <p class="desc">
          Prose drives model reasoning while sandboxed Lua 5.5 controls branching, loops, parallel fan-out, tools, and typed state. Validate any prompt offline in milliseconds with <code class="mono accent-code">--check</code> before spending a single token.
        </p>
        <div class="code-block">
          <div class="code-bar mono"><span>terminal</span></div>
          <pre class="mono">{hello_run}</pre>
        </div>
      </div>
      <div class="code-block">
        <div class="code-bar mono"><span>hello.md</span></div>
        <pre class="mono">{hello_code}</pre>
      </div>
    </div>
  </section>

  <!-- Row 2: Code Left | Prose Right -->
  <section id="mcp" class="glass-sec">
    <div class="two">
      <div>
        <div class="code-block">
          <div class="code-bar mono"><span>.cursor/mcp.json</span></div>
          <pre class="mono">{mcp_code}</pre>
        </div>
        <div class="prompt-callout">
          <small class="mono">In your existing AI chat</small>
          "Help me write a Runvil prompt that researches a topic in parallel, deduplicates sources in Lua, and writes a tight brief."
        </div>
      </div>
      <div>
        <div class="sec-label mono">02 // YOUR EXISTING AI HARNESS</div>
        <h2>Keep Cursor, Grok Build, Claude Code, or Codex.</h2>
        <p class="desc">
          You do not need to learn a new IDE or hand-write prompts from scratch. Connect the built-in Runvil MCP server once and ask your coding agent to write a prompt for you.
        </p>
        <p class="desc">
          Because your harness sees <code class="mono accent-code">runvil_doc</code>, <code class="mono accent-code">runvil_check</code>, <code class="mono accent-code">runvil_run</code>, <code class="mono accent-code">runvil_inspect</code>, and <code class="mono accent-code">runvil_replay</code>, it explores the live documentation on its own, tests edits, and loops until your prompt performs.
        </p>
      </div>
    </div>
  </section>

  <!-- Row 3: Prose Left | Terminal Right -->
  <section id="replay" class="glass-sec">
    <div class="two">
      <div>
        <div class="sec-label mono">03 // TIME-TRAVEL REPLAY &amp; TOKEN DIFFS</div>
        <h2>Edit downstream without paying twice.</h2>
        <p class="desc">
          Record runs in SQLite with <code class="mono accent-code">--journal</code>, pause at section breakpoints with <code class="mono accent-code">--stop-after</code>, and inspect reconstructed files and per-section token attribution.
        </p>
        <p class="desc">
          When you refine a late section, <code class="mono accent-code">runvil replay</code> reuses every prior LLM and web search call straight from the journal and diffs token spend across runs.
        </p>
      </div>
      <div class="code-block">
        <div class="code-bar mono"><span>debug &amp; replay</span></div>
        <pre class="mono">{replay_code}</pre>
      </div>
    </div>
  </section>

  <!-- Row 4: Screenshot Left | Prose Right -->
  <section id="credentials" class="glass-sec">
    <div class="two">
      <div class="shot"><img src="assets/credentials.png" alt="Runvil Credentials Console showing Anthropic, OpenAI, Google Gemini, and local Unsloth Studio"></div>
      <div>
        <div class="sec-label mono">04 // CREDENTIALS &amp; LOCAL MODELS</div>
        <h2>Configure keys and local Unsloth models once.</h2>
        <p class="desc">
          Run <code class="mono accent-code">runvil login</code> to open the browser console. Paste keys for Anthropic, OpenAI (ChatGPT), Google Gemini, or OpenRouter (1-click OAuth PKCE), or point at local <strong>Unsloth Studio</strong> (<code class="mono accent-code">unsloth/&lt;model&gt;</code>), RunPod, and custom endpoints.
        </p>
        <p class="desc">
          Runvil saves everything directly in your native OS keyring (with an encrypted vault fallback) and remembers your model role bindings (<code class="mono">strong</code>, <code class="mono">fast</code>, <code class="mono">small</code>, <code class="mono">creative</code>) across every project.
        </p>
      </div>
    </div>
  </section>

  <!-- Row 5: Prose Left | Screenshot Right -->
  <section id="docs" class="glass-sec">
    <div class="two">
      <div>
        <div class="sec-label mono">05 // SELF-HOSTED DOCUMENTATION</div>
        <h2>Scoped, token-budgeted docs inside the binary.</h2>
        <p class="desc">
          No hunting through stale wikis or stuffing megabytes into context. Query exact language globals, Pack schemas, or CLI flags on demand with <code class="mono accent-code">runvil doc</code> and <code class="mono accent-code">runvil --help-model</code>, or let your AI harness pull only what it needs via <code class="mono accent-code">runvil_doc</code>.
        </p>
      </div>
      <div class="shot"><img src="assets/docs-preview.png" alt="Terminal preview of runvil doc showing built-in scopes and installed packs"></div>
    </div>
  </section>

  <!-- Row 6: Full-width Forge Ribbon + Reference Directory -->
  <section id="reference" class="glass-sec">
    <div class="shot forge-shot"><img src="assets/ribbon-forge.jpg" alt="Runvil Modern Robotic Forge"></div>
    <div class="sec-label mono">06 // REFERENCE DIRECTORY</div>
    <h2>Guides &amp; Rust API Crates</h2>
    <table class="ref-table">
      <thead>
        <tr><th>Documentation</th><th>Kind</th><th>Covers</th></tr>
      </thead>
      <tbody>
{rows_html}
      </tbody>
    </table>
  </section>

  <footer class="mono">
    <span>runvil // BSL-1.0 // C++ Alliance</span>
    <a href="https://github.com/cppalliance/runvil-agent">github.com/cppalliance/runvil-agent</a>
  </footer>
</div>
</body>
</html>
"""


def build_rustdoc(root: Path, core: Path, site: Path) -> None:
    target_dir = root / "target" / "site-doc"
    banner = root / "guide" / "chrome" / "banner.html"
    flags = f"--html-before-content\x1f{banner}"
    env = os.environ.copy()
    cargo = env.get("CARGO", "cargo")
    for folder, krate, _ in RUSTDOC_SITES:
        subprocess.run([cargo, "clean", "--doc", "--target-dir", str(target_dir)], cwd=core, check=True)
        doc_env = env.copy()
        doc_env["CARGO_ENCODED_RUSTDOCFLAGS"] = flags
        subprocess.run(
            [cargo, "doc", "-p", krate, "--no-deps", "--target-dir", str(target_dir)],
            cwd=core,
            env=doc_env,
            check=True,
        )
        out_dir = site / folder
        shutil.copytree(target_dir / "doc", out_dir, dirs_exist_ok=True)
        crate_page = f"{krate.replace('-', '_')}/index.html"
        (out_dir / "index.html").write_text(
            "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n"
            f'<meta http-equiv="refresh" content="0; url={crate_page}">\n'
            f"<title>{html.escape(krate)}</title>\n</head>\n<body>\n"
            f'<p><a href="{crate_page}">{html.escape(krate)}</a></p>\n</body>\n</html>\n',
            encoding="utf-8",
        )


def collect_ids(html_text: str) -> set[str]:
    return set(re.findall(r'\bid="([^"]+)"', html_text))


def check_links(site: Path, skip_rustdoc: bool) -> None:
    rustdoc_folders = {folder for folder, _, _ in RUSTDOC_SITES}
    html_pages: list[Path] = []
    for p in sorted(site.rglob("*.html")):
        rel = p.relative_to(site)
        if rel.parts and rel.parts[0] in rustdoc_folders:
            continue
        html_pages.append(p)

    ids_cache: dict[Path, set[str]] = {}
    broken: list[str] = []

    for page in html_pages:
        text = page.read_text(encoding="utf-8")
        ids_cache[page] = collect_ids(text)

    for page in html_pages:
        rel_page = page.relative_to(site).as_posix()
        text = page.read_text(encoding="utf-8")
        for attr in ("href", "src"):
            for m in re.finditer(rf'{attr}="([^"]+)"', text):
                target = m.group(1)
                if target.startswith(IGNORED_PREFIXES):
                    continue
                path_part, _, frag = target.partition("#")
                resolved = (page.parent / path_part).resolve() if path_part else page.resolve()
                try:
                    rel_target = resolved.relative_to(site.resolve())
                except ValueError:
                    broken.append(f"{rel_page}: {target} (leaves site root)")
                    continue
                if skip_rustdoc and rel_target.parts and rel_target.parts[0] in rustdoc_folders:
                    continue
                if not resolved.is_file():
                    broken.append(f"{rel_page}: {target} (no such file)")
                    continue
                if frag and resolved.suffix.lower() == ".html":
                    if resolved not in ids_cache:
                        ids_cache[resolved] = collect_ids(resolved.read_text(encoding="utf-8"))
                    if frag not in ids_cache[resolved]:
                        broken.append(f"{rel_page}: {target} (missing anchor #{frag})")

    if broken:
        raise RuntimeError(f"site: {site} has {len(broken)} broken link(s):\n" + "\n".join(broken))


def build_site(
    root: Path,
    docs_root: Path,
    core_root: Path | None,
    out_site: Path,
) -> Path:
    guide_dir = root / "guide"
    docs_src = docs_root / "src"
    if not docs_src.is_dir():
        raise RuntimeError(f"site: {docs_src} is not a directory")

    if out_site.exists():
        shutil.rmtree(out_site)
    out_site.mkdir(parents=True, exist_ok=True)

    books = [read_book_meta(guide_dir, docs_src, slug, part) for slug, part in BOOKS]
    for book in books:
        write_book(out_site, book, books)

    if core_root is not None:
        build_rustdoc(root, core_root, out_site)

    shutil.copytree(guide_dir / "landing", out_site, dirs_exist_ok=True)
    (out_site / "index.html").write_text(render_landing_page(books), encoding="utf-8")

    check_links(out_site, skip_rustdoc=(core_root is None))
    return out_site


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Build the Runvil static documentation site.")
    parser.add_argument("--books-only", action="store_true", help="Skip cargo doc rustdoc build.")
    parser.add_argument("--out", default=None, help="Output directory (default: <repo>/target/site).")
    args = parser.parse_args(argv)

    root = Path(__file__).resolve().parent.parent
    docs_root = checkout_root(DOCS_VAR, "runvil-docs", os.environ.get(DOCS_VAR))
    core_root = None if args.books_only else checkout_root(CORE_VAR, "runvil-core", os.environ.get(CORE_VAR))
    out_site = Path(args.out).resolve() if args.out else root / "target" / "site"

    built = build_site(root, docs_root, core_root, out_site)
    print(f"site: built {built}")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        print(exc, file=sys.stderr)
        raise SystemExit(1)
