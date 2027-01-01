#!/usr/bin/env python3
"""Zero-JS Amber & Steel static site generator for runvil.org.

Builds:
  - Landing page at `<out>/index.html` with unrolled, alternating-side rows
    and zero JavaScript.
  - Architecture introduction at `<out>/introduction.html` from `RUNVIL_DOCS`.
  - Focused Card Reader HTML books under `<out>/<book>/`:
      * `agent/`      from `site/guides/agent/`
      * `language/`   from `site/guides/language/`
    plus single-file Markdown exports `<out>/runvil-<book>-guide.md`.
  - Strict verification of every relative `href`, `#anchor`, and `src` asset.
"""

from __future__ import annotations

import argparse
import html
import os
import re
import shutil
import sys
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from pathlib import Path

DOCS_VAR = "RUNVIL_DOCS"
CORE_VAR = "RUNVIL_CORE"
AGENT_VAR = "RUNVIL_AGENT"
PLUGIN_STD_VAR = "RUNVIL_PLUGIN_STD"
PLUGIN_WEB_VAR = "RUNVIL_PLUGIN_WEB"
PLUGIN_MCP_VAR = "RUNVIL_PLUGIN_MCP"
PLUGIN_RAG_VAR = "RUNVIL_PLUGIN_RAG"
PLUGIN_URLS_VAR = "RUNVIL_PLUGIN_URLS"

DOCS_BOOKS: tuple[tuple[str, str, str, str], ...] = (
    ("agent", "Agent Guide", "Runvil Agent Guide", "Connect your harness to MCP, configure API keys, and run local models"),
    ("language", "Language Guide", "Runvil Language Guide", "Writing prompts in Markdown and Lua (5 min / 30 min / 4 hr)"),
)

INSTALLER_SCRIPTS: tuple[str, ...] = ("install.ps1", "install.sh")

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
    html_name: str
    title: str
    raw_markdown: str
    group: str = ""
    inject_h1: bool = False


@dataclass(frozen=True)
class BookMeta:
    slug: str
    nav_label: str
    part_title: str
    title: str
    description: str
    chapters: list[Chapter]
    asset_dirs: tuple[Path, ...] = ()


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
    before_frag, has_frag, frag = href.partition("#")
    path_part, has_query, query = before_frag.partition("?")
    if path_part.endswith(".md"):
        path_part = path_part[:-3] + ".html"
    out = path_part + (f"?{query}" if has_query else "")
    if has_frag:
        return f"{out}#{frag}" if out else f"#{frag}"
    return out


def highlight_lua(code: str) -> str:
    out: list[str] = []
    i = 0
    n = len(code)
    while i < n:
        ch = code[i]
        if code.startswith("--", i):
            end = code.find("\n", i)
            if end == -1:
                end = n
            out.append(f'<span class="cm">{html.escape(code[i:end])}</span>')
            i = end
            continue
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
        if ch.isdigit() and (i == 0 or not (code[i - 1].isalnum() or code[i - 1] == "_")):
            j = i
            while j < n and (code[j].isdigit() or code[j] in ".xXaAbBcCdDeEfF_"):
                j += 1
            out.append(f'<span class="num">{html.escape(code[i:j])}</span>')
            i = j
            continue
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
    code_slots: list[str] = []
    code_plain_slots: list[str] = []

    def stash_code(m: re.Match[str]) -> str:
        idx = len(code_slots)
        raw_code = m.group(2)
        code_slots.append(f'<code class="inline">{html.escape(raw_code)}</code>')
        code_plain_slots.append(raw_code)
        return f"\x00CODE{idx}\x00"

    text = re.sub(r"(`+)(.+?)\1", stash_code, text)

    img_slots: list[str] = []

    def stash_image(m: re.Match[str]) -> str:
        alt_raw = m.group(1)
        for i, plain in enumerate(code_plain_slots):
            alt_raw = alt_raw.replace(f"\x00CODE{i}\x00", plain)
        src = m.group(2).strip()
        idx = len(img_slots)
        img_slots.append(
            f'<img src="{html.escape(src, quote=True)}" alt="{html.escape(alt_raw, quote=True)}">'
        )
        return f"\x00IMG{idx}\x00"

    text = re.sub(r"!\[([^\[\]]*)\]\(([^()\s]+(?:\([^()]*\)[^()\s]*)*)\)", stash_image, text)

    link_slots: list[str] = []

    def stash_link(m: re.Match[str]) -> str:
        label_raw = m.group(1)
        href = rewrite_href(m.group(2).strip())
        label = render_emphasis(html.escape(label_raw))
        for i, c in enumerate(code_slots):
            label = label.replace(f"\x00CODE{i}\x00", c)
        for i, im in enumerate(img_slots):
            label = label.replace(f"\x00IMG{i}\x00", im)
        idx = len(link_slots)
        link_slots.append(f'<a href="{html.escape(href, quote=True)}">{label}</a>')
        return f"\x00LINK{idx}\x00"

    text = re.sub(r"\[([^\[\]]+)\]\(([^()\s]+(?:\([^()]*\)[^()\s]*)*)\)", stash_link, text)

    escaped = html.escape(text)
    escaped = render_emphasis(escaped)

    for i, lnk in enumerate(link_slots):
        escaped = escaped.replace(f"\x00LINK{i}\x00", lnk)
    for i, im in enumerate(img_slots):
        escaped = escaped.replace(f"\x00IMG{i}\x00", im)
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


def _open_fence(line: str) -> tuple[str, int, str] | None:
    m_fence = re.match(r"^(`{3,}|~{3,})(.*)$", line.rstrip("\r\n"))
    if not m_fence:
        return None
    fence_str = m_fence.group(1)
    fchar = fence_str[0]
    info = m_fence.group(2).strip()
    if fchar == "`" and "`" in info:
        return None
    return fchar, len(fence_str), info


def _is_closing_fence(line: str, fchar: str, flen: int) -> bool:
    cand_s = line.strip()
    return len(cand_s) >= flen and all(c == fchar for c in cand_s)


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

        opened = _open_fence(line)
        if opened is not None:
            fchar, flen, lang = opened
            code_lines: list[str] = []
            i += 1
            while i < n:
                cand = lines[i]
                if _is_closing_fence(cand, fchar, flen):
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

        if re.fullmatch(r"(-{3,}|\*{3,}|_{3,})", stripped):
            parts.append("<hr>")
            i += 1
            continue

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

        if line.lstrip().startswith(">"):
            bq_lines: list[str] = []
            while i < n and lines[i].lstrip().startswith(">"):
                bq_lines.append(re.sub(r"^\s*>\s?", "", lines[i]))
                i += 1
            parts.append(f'<blockquote class="callout">{render_inline(" ".join(bq_lines))}</blockquote>')
            continue

        if re.match(r"^\s*[-*]\s+", line):
            items: list[str] = []
            while i < n and re.match(r"^\s*[-*]\s+", lines[i]):
                item_lines = [re.sub(r"^\s*[-*]\s+", "", lines[i])]
                i += 1
                while (
                    i < n
                    and lines[i].strip()
                    and not re.match(r"^\s*([-*]|\d+\.)\s+", lines[i])
                    and not re.match(r"^(#{1,6}\s|>)", lines[i])
                    and _open_fence(lines[i]) is None
                ):
                    item_lines.append(lines[i].strip())
                    i += 1
                items.append(f'<li>{render_inline(" ".join(item_lines))}</li>')
            parts.append(f'<ul class="doc-list">{"".join(items)}</ul>')
            continue

        if re.match(r"^\s*\d+\.\s+", line):
            items = []
            while i < n and re.match(r"^\s*\d+\.\s+", lines[i]):
                item_lines = [re.sub(r"^\s*\d+\.\s+", "", lines[i])]
                i += 1
                while (
                    i < n
                    and lines[i].strip()
                    and not re.match(r"^\s*([-*]|\d+\.)\s+", lines[i])
                    and not re.match(r"^(#{1,6}\s|>)", lines[i])
                    and _open_fence(lines[i]) is None
                ):
                    item_lines.append(lines[i].strip())
                    i += 1
                items.append(f'<li>{render_inline(" ".join(item_lines))}</li>')
            parts.append(f'<ol class="doc-list">{"".join(items)}</ol>')
            continue

        para_lines = [stripped]
        i += 1
        while i < n:
            nxt = lines[i]
            nxt_s = nxt.strip()
            if (
                not nxt_s
                or _open_fence(nxt) is not None
                or re.match(r"^(#{1,6}\s|>|\s*[-*]\s+|\s*\d+\.\s+)", nxt)
                or re.fullmatch(r"(-{3,}|\*{3,}|_{3,})", nxt_s)
                or ("|" in nxt and i + 1 < n and is_table_sep(lines[i + 1]))
            ):
                break
            para_lines.append(nxt_s)
            i += 1
        parts.append(f'<p>{render_inline(" ".join(para_lines))}</p>')

    return "\n".join(parts), headings


def unfenced_lines(lines: list[str]) -> Iterator[tuple[int, str]]:
    in_fence: tuple[str, int] | None = None
    for i, line in enumerate(lines):
        if in_fence is not None:
            if _is_closing_fence(line, in_fence[0], in_fence[1]):
                in_fence = None
            continue
        opened = _open_fence(line)
        if opened is not None:
            in_fence = (opened[0], opened[1])
            continue
        yield i, line


def first_h1(raw: str) -> str | None:
    for _, line in unfenced_lines(raw.lstrip("\ufeff").splitlines()):
        if line.startswith("# "):
            cand = line[2:].strip()
            if cand:
                return re.sub(r"`([^`]*)`", r"\1", cand)
    return None


def checkout_root(var: str, repo_name: str, value: str | None) -> Path:
    help_msg = f"set {var} to the root of a {repo_name} checkout"
    if not value or not value.strip():
        raise RuntimeError(f"site: {var} is not set; {help_msg}")
    root = Path(value).resolve()
    if not root.is_dir():
        raise RuntimeError(f"site: {var} names {root}, which is not a directory; {help_msg}")
    return root


def optional_checkout(root: Path, var: str, sibling_name: str, explicit: Path | None) -> Path | None:
    if explicit is not None:
        return explicit
    val = os.environ.get(var, "").strip()
    if val:
        p = Path(val).resolve()
        if not p.is_dir():
            raise RuntimeError(f"site: {var} names {p}, which is not a directory")
        return p
    sibling = (root.parent / sibling_name).resolve()
    return sibling if sibling.is_dir() else None


def read_docs_book(docs_src: Path, slug: str, part_title: str, title: str, description: str) -> BookMeta | None:
    set_dir = docs_src / slug
    if not set_dir.is_dir():
        return None
    chapters: list[Chapter] = []
    for p in sorted(set_dir.iterdir(), key=lambda x: x.name):
        if p.is_file() and p.suffix.lower() == ".md" and p.name.lower() != "index.md":
            raw = p.read_text(encoding="utf-8")
            h1 = first_h1(raw)
            if not h1:
                raise RuntimeError(f"site: no H1 title in {p}")
            chapters.append(Chapter(html_name=p.stem + ".html", title=h1, raw_markdown=raw))
    if not chapters:
        raise RuntimeError(f"site: no chapters found in {set_dir}")
    nav_label = slug.capitalize() + " Guide"
    return BookMeta(
        slug=slug,
        nav_label=nav_label,
        part_title=part_title,
        title=title,
        description=description,
        chapters=chapters,
        asset_dirs=(set_dir,),
    )


def strip_frontmatter(text: str) -> str:
    """Drop a leading YAML frontmatter block (`--- ... ---`) from help Markdown."""
    if not text.startswith("---\n") and not text.startswith("---\r\n"):
        return text
    lines = text.splitlines(keepends=True)
    for idx in range(1, len(lines)):
        if lines[idx].strip() == "---":
            return "".join(lines[idx + 1 :]).lstrip("\r\n")
    return text


def read_cli_book(agent_root: Path | None, core_root: Path | None = None) -> BookMeta | None:
    help_agent = core_root / "help" / "agent" if core_root is not None else None
    if help_agent is not None and help_agent.is_dir():
        docs_dir = help_agent
        specs = (
            ("model-card.md", "01-model-card.html", "Model Entry Card"),
            ("cli.md", "02-cli-reference.html", "CLI, Auth & MCP Reference"),
            ("workspaces.md", "03-workspaces.html", "Workspaces"),
            ("mcp-server.md", "04-mcp-server.html", "MCP Server"),
            ("mcp-client.md", "05-mcp-client.html", "Outbound MCP Clients"),
            ("jobs.md", "06-jobs.html", "Background Jobs"),
            ("replay.md", "07-replay.html", "Replay & Debugging"),
        )
    elif agent_root is not None and (agent_root / "docs").is_dir():
        docs_dir = agent_root / "docs"
        specs = (
            ("model-card.md", "01-model-card.html", "Model Entry Card"),
            ("cli.md", "02-cli-reference.html", "CLI, Auth & MCP Reference"),
            ("workspaces.md", "03-workspaces.html", "Workspaces"),
        )
    else:
        return None
    chapters: list[Chapter] = []
    for src_name, html_name, fallback_title in specs:
        p = docs_dir / src_name
        if not p.is_file():
            continue
        raw = strip_frontmatter(p.read_text(encoding="utf-8"))
        title = first_h1(raw) or fallback_title
        chapters.append(
            Chapter(
                html_name=html_name,
                title=title,
                raw_markdown=raw,
                inject_h1=first_h1(raw) is None,
            )
        )
    if not chapters:
        return None
    return BookMeta(
        slug="cli",
        nav_label="CLI & MCP",
        part_title="CLI, Credentials & MCP",
        title="Runvil CLI & MCP Reference",
        description="Command-line flags, replay debugging, OS keyring auth, model roles, and MCP server",
        chapters=chapters,
        asset_dirs=(docs_dir,),
    )


CORE_BLOB_BASE = "https://github.com/cppalliance/runvil-core/blob/master/"
CORE_RAW_BASE = "https://raw.githubusercontent.com/cppalliance/runvil-core/master/"


def _rewrite_unfenced_blocks(raw: str, rewrite: Callable[[str], str]) -> str:
    lines = raw.splitlines(keepends=True)
    n = len(lines)
    unfenced = {i for i, _ in unfenced_lines(lines)}
    out: list[str] = []
    i = 0

    while i < n:
        line = lines[i]
        if i not in unfenced:
            out.append(line)
            i += 1
            continue
        stripped = line.strip()
        if not stripped:
            out.append(line)
            i += 1
            continue
        if re.match(r"^(#{1,6})\s+(.+?)\s*$", line) or re.fullmatch(r"(-{3,}|\*{3,}|_{3,})", stripped):
            out.append(rewrite(line))
            i += 1
            continue
        if "|" in line and i + 1 < n and (i + 1) in unfenced and is_table_sep(lines[i + 1]):
            out.append(rewrite(line))
            out.append(lines[i + 1])
            i += 2
            while i < n and i in unfenced and lines[i].strip() and "|" in lines[i]:
                out.append(rewrite(lines[i]))
                i += 1
            continue
        if line.lstrip().startswith(">"):
            bq_lines = [line]
            i += 1
            while i < n and i in unfenced and lines[i].lstrip().startswith(">"):
                bq_lines.append(lines[i])
                i += 1
            out.append(rewrite("".join(bq_lines)))
            continue
        if re.match(r"^\s*([-*]|\d+\.)\s+", line):
            item_lines = [line]
            i += 1
            while (
                i < n
                and i in unfenced
                and lines[i].strip()
                and not re.match(r"^\s*([-*]|\d+\.)\s+", lines[i])
                and not re.match(r"^(#{1,6}\s|>)", lines[i])
            ):
                item_lines.append(lines[i])
                i += 1
            out.append(rewrite("".join(item_lines)))
            continue
        para_lines = [line]
        i += 1
        while i < n and i in unfenced:
            nxt = lines[i]
            nxt_s = nxt.strip()
            if (
                not nxt_s
                or re.match(r"^(#{1,6}\s|>|\s*[-*]\s+|\s*\d+\.\s+)", nxt)
                or re.fullmatch(r"(-{3,}|\*{3,}|_{3,})", nxt_s)
                or ("|" in nxt and i + 1 < n and (i + 1) in unfenced and is_table_sep(lines[i + 1]))
            ):
                break
            para_lines.append(nxt)
            i += 1
        out.append(rewrite("".join(para_lines)))

    return "".join(out)


def _rewrite_core_links(text: str) -> str:
    code_slots: list[str] = []

    def stash_code(m: re.Match[str]) -> str:
        idx = len(code_slots)
        code_slots.append(m.group(0))
        return f"\x00CODE{idx}\x00"

    masked = re.sub(r"(`+).+?\1", stash_code, text, flags=re.DOTALL)
    masked = re.sub(
        r"!\[([^\[\]]*)\]\(\.\./(?!\.\./)",
        lambda m: f"![{m.group(1)}]({CORE_RAW_BASE}",
        masked,
    )
    masked = re.sub(
        r"\]\(\.\./(?!\.\./)",
        f"]({CORE_BLOB_BASE}",
        masked,
    )
    for i, slot in enumerate(code_slots):
        masked = masked.replace(f"\x00CODE{i}\x00", slot)
    return masked


def read_core_chapter(path: Path) -> str:
    """Resolve links out of Core's docs directory before either export."""
    return _rewrite_unfenced_blocks(path.read_text(encoding="utf-8"), _rewrite_core_links)


def read_rag_chapter(path: Path, names: dict[str, str]) -> str:
    """Resolve sibling links to the names used by the flat reference book."""
    lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
    for i, line in unfenced_lines(lines):
        lines[i] = re.sub(
            r"(`+).+?\1|\]\(([^?#()\s]+\.md)(?=[?#)])",
            lambda m: m[0] if m[1] else "](" + names.get(m[2].removeprefix("./"), m[2]),
            line,
        )
    return "".join(lines)


def read_help_reference_book(help_dir: Path) -> BookMeta | None:
    chapters: list[Chapter] = []
    asset_dirs: list[Path] = []

    manual_dir = help_dir / "manual"
    if manual_dir.is_dir():
        asset_dirs.append(manual_dir)
        for src_name, html_name, fallback_title in (
            ("index.md", "language.html", "Language Specification"),
            ("frontmatter.md", "manual-frontmatter.html", "Frontmatter"),
            ("sections.md", "manual-sections.html", "Sections"),
            ("fences.md", "manual-fences.html", "Fences"),
            ("sandbox.md", "manual-sandbox.html", "Lua Sandbox"),
            ("errors.md", "manual-errors.html", "Errors"),
        ):
            p = manual_dir / src_name
            if p.is_file():
                raw = strip_frontmatter(p.read_text(encoding="utf-8"))
                chapters.append(
                    Chapter(
                        html_name=html_name,
                        title=first_h1(raw) or fallback_title,
                        raw_markdown=raw,
                        group="Core Reference",
                        inject_h1=first_h1(raw) is None,
                    )
                )

    guide_dir = help_dir / "guide"
    if guide_dir.is_dir():
        asset_dirs.append(guide_dir)
        for src_name, html_name, fallback_title in (
            ("practices.md", "practices.html", "Prompting Best Practices"),
            ("pipelines.md", "pipelines.html", "Pipelines"),
        ):
            p = guide_dir / src_name
            if p.is_file():
                raw = strip_frontmatter(p.read_text(encoding="utf-8"))
                chapters.append(
                    Chapter(
                        html_name=html_name,
                        title=first_h1(raw) or fallback_title,
                        raw_markdown=raw,
                        group="Core Reference",
                        inject_h1=first_h1(raw) is None,
                    )
                )

    ref_dir = help_dir / "reference"
    if ref_dir.is_dir():
        asset_dirs.append(ref_dir)
        models_md = ref_dir / "models.md"
        if models_md.is_file():
            raw = strip_frontmatter(models_md.read_text(encoding="utf-8"))
            chapters.append(
                Chapter(
                    html_name="inference.html",
                    title="Models & Inference",
                    raw_markdown=raw,
                    group="Core Reference",
                    inject_h1=first_h1(raw) is None,
                )
            )
        for p in sorted(ref_dir.glob("*.md"), key=lambda x: x.name):
            if p.name.lower() == "index.md":
                continue
            raw = strip_frontmatter(p.read_text(encoding="utf-8"))
            chapters.append(
                Chapter(
                    html_name=f"engine-{p.stem}.html",
                    title=f"engine/{p.stem}",
                    raw_markdown=raw,
                    group="Lua Globals (engine/*)",
                    inject_h1=first_h1(raw) is None,
                )
            )

    plugins_dir = help_dir / "plugins"
    if plugins_dir.is_dir():
        pack_groups = (
            ("std", "Filesystem Tools (std/*)"),
            ("web", "Web Tools (web/*)"),
            ("urls", "URLs (urls)"),
            ("lexical", "Lexical Search (lexical)"),
            ("mcp", "MCP Client (mcp)"),
            ("rag", "Retrieval Tools (rag/*)"),
            ("terminal", "Terminal Tools (terminal/*)"),
            ("bash", "Bash Tools (bash/*)"),
        )
        for pack, _ in pack_groups:
            index_md = plugins_dir / pack / "index.md"
            if index_md.is_file():
                asset_dirs.append(index_md.parent)
                raw = strip_frontmatter(index_md.read_text(encoding="utf-8"))
                chapters.append(
                    Chapter(
                        html_name=f"pack-{pack}.html",
                        title=f"{pack} (Pack)",
                        raw_markdown=raw,
                        group="Built-in Packs",
                        inject_h1=first_h1(raw) is None,
                    )
                )
        for pack, tool_group in pack_groups:
            tools_dir = plugins_dir / pack / "tools"
            if tools_dir.is_dir():
                asset_dirs.append(tools_dir)
                for p in sorted(tools_dir.glob("*.md"), key=lambda x: x.name):
                    raw = strip_frontmatter(p.read_text(encoding="utf-8"))
                    chapters.append(
                        Chapter(
                            html_name=f"{pack}-{p.stem}.html",
                            title=f"{pack}/{p.stem}",
                            raw_markdown=raw,
                            group=tool_group,
                            inject_h1=first_h1(raw) is None,
                        )
                    )

    if not chapters:
        return None
    return BookMeta(
        slug="reference",
        nav_label="Engine & Packs",
        part_title="Engine & Packs Manual",
        title="Engine & Packs Reference",
        description="Compact specifications for every Lua global (`engine/*`) and built-in Pack (`std`, `web`, `urls`, `lexical`, `mcp`, `rag`, `terminal`, `bash`)",
        chapters=chapters,
        asset_dirs=tuple(asset_dirs),
    )


def read_reference_book(
    core_root: Path | None,
    std_root: Path | None,
    web_root: Path | None,
    urls_root: Path | None,
    mcp_root: Path | None = None,
    rag_root: Path | None = None,
) -> BookMeta | None:
    if core_root is not None and (core_root / "help").is_dir():
        return read_help_reference_book(core_root / "help")

    chapters: list[Chapter] = []
    asset_dirs: list[Path] = []

    if core_root is not None and (core_root / "docs").is_dir():
        cdocs = core_root / "docs"
        asset_dirs.append(cdocs)
        for src_name, html_name, title in (
            ("language.md", "language.html", "Language Specification"),
            ("practices.md", "practices.html", "Prompting Best Practices"),
            ("inference.md", "inference.html", "Rust Inference"),
        ):
            p = cdocs / src_name
            if p.is_file():
                chapters.append(Chapter(html_name=html_name, title=title, raw_markdown=read_core_chapter(p), group="Core Reference"))

        engine_dir = cdocs / "engine"
        if engine_dir.is_dir():
            asset_dirs.append(engine_dir)
            for p in sorted(engine_dir.glob("*.md"), key=lambda x: x.name):
                chapters.append(
                    Chapter(
                        html_name=f"engine-{p.stem}.html",
                        title=f"engine/{p.stem}",
                        raw_markdown=p.read_text(encoding="utf-8"),
                        group="Lua Globals (engine/*)",
                    )
                )

        lex = cdocs / "plugin-lexical.md"
        if not lex.is_file():
            lex = core_root / "crates-plugins" / "lexical" / "docs" / "plugin-lexical.md"
        if lex.is_file():
            chapters.append(
                Chapter(
                    html_name="pack-lexical.html",
                    title="lexical (Pack)",
                    raw_markdown=lex.read_text(encoding="utf-8"),
                    group="Built-in Packs",
                )
            )

    if urls_root is not None:
        udocs = urls_root / "docs"
        up = udocs / "plugin-urls.md"
        if up.is_file():
            asset_dirs.append(udocs)
            chapters.append(
                Chapter(
                    html_name="pack-urls.html",
                    title="urls (Pack)",
                    raw_markdown=up.read_text(encoding="utf-8"),
                    group="Built-in Packs",
                )
            )

    if mcp_root is not None:
        mcp_doc = mcp_root / "docs" / "plugin-mcp.md"
        if mcp_doc.is_file():
            asset_dirs.append(mcp_doc.parent)
            chapters.append(Chapter(
                html_name="pack-mcp.html",
                title="mcp (Agent Pack)",
                raw_markdown=mcp_doc.read_text(encoding="utf-8"),
                group="Built-in Packs",
            ))

    if rag_root is not None:
        rag_docs = rag_root / "crates" / "plugin-rag" / "docs"
        prelude = rag_docs / "plugin-rag.md"
        if prelude.is_file():
            tools = rag_docs / "tools"
            asset_dirs.extend((rag_docs, tools))
            notes = sorted(tools.glob("*.md"))
            tool_links = {p.name: f"rag-{p.name}" for p in notes}
            pack_links = {f"tools/{name}": target for name, target in tool_links.items()}
            chapters.append(Chapter(
                html_name="pack-rag.html",
                title="rag (Pack)",
                raw_markdown=read_rag_chapter(prelude, pack_links),
                group="Built-in Packs",
            ))
            tool_links["../plugin-rag.md"] = "pack-rag.md"
            for p in notes:
                chapters.append(Chapter(
                    html_name=f"rag-{p.stem}.html",
                    title=f"rag/{p.stem}",
                    raw_markdown=read_rag_chapter(p, tool_links),
                    group="Retrieval Tools (rag/*)",
                ))

    if web_root is not None and (web_root / "docs" / "tools").is_dir():
        wtools = web_root / "docs" / "tools"
        asset_dirs.append(wtools)
        for p in sorted(wtools.glob("*.md"), key=lambda x: x.name):
            chapters.append(
                Chapter(
                    html_name=f"web-{p.stem}.html",
                    title=f"web/{p.stem}",
                    raw_markdown=p.read_text(encoding="utf-8"),
                    group="Web & MCP Tools",
                )
            )

    if core_root is not None and (core_root / "docs" / "tools").is_dir():
        ctools = core_root / "docs" / "tools"
        asset_dirs.append(ctools)
        for p in sorted(ctools.glob("*.md"), key=lambda x: x.name):
            short = p.stem.removeprefix("mcp-")
            chapters.append(
                Chapter(
                    html_name=f"mcp-{short}.html",
                    title=f"mcp/{short}",
                    raw_markdown=p.read_text(encoding="utf-8"),
                    group="Web & MCP Tools",
                    inject_h1=True,
                )
            )

    if std_root is not None and (std_root / "docs" / "tools").is_dir():
        stools = std_root / "docs" / "tools"
        asset_dirs.append(stools)
        for p in sorted(stools.glob("*.md"), key=lambda x: x.name):
            chapters.append(
                Chapter(
                    html_name=f"std-{p.stem}.html",
                    title=f"std/{p.stem}",
                    raw_markdown=p.read_text(encoding="utf-8"),
                    group="Filesystem Tools (std/*)",
                    inject_h1=True,
                )
            )

    if not chapters:
        return None
    return BookMeta(
        slug="reference",
        nav_label="Engine & Packs",
        part_title="Engine & Packs Manual",
        title="Engine & Packs Reference",
        description="Compact specifications for every Lua global (`engine/*`) and built-in Pack (`std`, `web`, `urls`, `lexical`, `mcp`, `rag`)",
        chapters=chapters,
        asset_dirs=tuple(asset_dirs),
    )


def render_book_sidebar(book: BookMeta, active_html: str) -> str:
    parts = [
        '<aside class="doc-sidebar">',
        f'<div class="sb-head">{html.escape(book.part_title)}</div>',
        f'<a class="sb-link{" active" if active_html == "index.html" else ""}" href="index.html">Overview</a>',
    ]
    current_group = ""
    for ch in book.chapters:
        if ch.group and ch.group != current_group:
            current_group = ch.group
            parts.append(f'<div class="sb-group-head">{html.escape(current_group)}</div>')
        cls = "sb-link active" if ch.html_name == active_html else "sb-link"
        parts.append(f'<a class="{cls}" href="{html.escape(ch.html_name)}">{html.escape(ch.title)}</a>')
    parts.append("</aside>")
    return "".join(parts)


def render_site_metadata(title: str, path: str = "", root_prefix: str = "") -> str:
    return f"""<link rel="icon" href="{root_prefix}favicon.ico">
<link rel="apple-touch-icon" href="{root_prefix}apple-touch-icon.png">
<link rel="manifest" href="{root_prefix}site.webmanifest">
<meta property="og:title" content="{html.escape(title)}">
<meta property="og:description" content="Deterministic Prompting Engine">
<meta property="og:type" content="website">
<meta property="og:url" content="https://runvil.org/{html.escape(path)}">
<meta property="og:image" content="https://runvil.org/social-preview.jpg">
<meta property="og:image:type" content="image/jpeg">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="Runvil, a smiling anvil in sneakers, runs from a desert toward a futuristic city.">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:image" content="https://runvil.org/social-preview.jpg">"""


def render_doc_shell(
    page_title: str,
    book: BookMeta | None,
    all_books: list[BookMeta],
    active_html: str,
    article_html: str,
    root_prefix: str = "../",
    has_intro: bool = True,
) -> str:
    book_links: list[str] = []
    if has_intro:
        book_links.append(
            f'<a class="btab{" active" if book is None else ""}" href="{root_prefix}introduction.html">Introduction</a>'
        )
    for b in all_books:
        cls = "btab active" if book is not None and b.slug == book.slug else "btab"
        book_links.append(
            f'<a class="{cls}" href="{root_prefix}{html.escape(b.slug)}/index.html">{html.escape(b.nav_label)}</a>'
        )
    sidebar = render_book_sidebar(book, active_html) if book is not None else ""
    grid_cls = "doc-grid" if book is not None else "doc-grid doc-grid-single"
    path = f"{book.slug}/{active_html}" if book else active_html
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(page_title)} - Runvil</title>
{render_site_metadata(page_title + " - Runvil", path, root_prefix)}
<link rel="stylesheet" href="{root_prefix}style.css">
</head>
<body class="doc-page">
<header class="doc-nav">
  <div class="doc-nav-left">
    <a class="brand mono" href="{root_prefix}index.html"><span class="led"></span><span>runvil</span></a>
    <nav class="doc-book-links">{"".join(book_links)}</nav>
  </div>
  <a class="mono nav-back" href="{root_prefix}index.html">&larr; All docs</a>
</header>
<div class="{grid_cls}">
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


def copy_book_assets(src_dir: Path, dst_dir: Path) -> None:
    for p in src_dir.rglob("*"):
        if p.is_file() and p.suffix.lower() != ".md":
            rel = p.relative_to(src_dir)
            target = dst_dir / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(p, target)


def write_book(out_site: Path, book: BookMeta, all_books: list[BookMeta], *, has_intro: bool = True) -> None:
    book_out = out_site / book.slug
    book_out.mkdir(parents=True, exist_ok=True)
    for asset_dir in book.asset_dirs:
        if asset_dir.is_dir():
            copy_book_assets(asset_dir, book_out)

    list_parts: list[str] = []
    current_group = ""
    for idx, ch in enumerate(book.chapters, 1):
        if ch.group and ch.group != current_group:
            current_group = ch.group
            list_parts.append(f'<div class="chapter-group mono">{html.escape(current_group)}</div>')
        list_parts.append(
            f'<a class="chapter-row" href="{html.escape(ch.html_name)}">'
            f'<span class="mono chapter-num">{idx:02d}</span>'
            f'<span class="chapter-title">{html.escape(ch.title)}</span>'
            "</a>"
        )
    overview_article = (
        f'<div class="crumb mono">{html.escape(book.title)} / <span>Overview</span></div>'
        f"<h1>{html.escape(book.part_title)}</h1>"
        f"<p>{render_inline(book.description)}</p>"
        f'<div class="chapter-list">{"".join(list_parts)}</div>'
    )
    (book_out / "index.html").write_text(
        render_doc_shell(book.title, book, all_books, "index.html", overview_article, has_intro=has_intro),
        encoding="utf-8",
    )

    for idx, ch in enumerate(book.chapters):
        body_html, _ = render_markdown(ch.raw_markdown)
        if ch.inject_h1:
            body_html = f'<h1 id="{html.escape(slugify(ch.title), quote=True)}"><code class="inline">{html.escape(ch.title)}</code></h1>\n' + body_html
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
            render_doc_shell(ch.title, book, all_books, ch.html_name, article, has_intro=has_intro),
            encoding="utf-8",
        )

    export_parts = [f"# {book.part_title}"]
    for ch in book.chapters:
        chunk = ch.raw_markdown.rstrip()
        if ch.inject_h1:
            chunk = f"# `{ch.title}`\n\n{chunk}"
        export_parts.append("\n---\n\n" + chunk)
    (out_site / f"runvil-{book.slug}-guide.md").write_text(
        "\n".join(export_parts) + "\n", encoding="utf-8"
    )


def write_introduction(out_site: Path, docs_src: Path, all_books: list[BookMeta]) -> bool:
    intro = docs_src / "introduction.md"
    if not intro.is_file():
        return False
    body_html, _ = render_markdown(intro.read_text(encoding="utf-8"))
    article = '<div class="crumb mono">Runvil / <span>Introduction</span></div>\n' + body_html
    (out_site / "introduction.html").write_text(
        render_doc_shell("Introduction", None, all_books, "introduction.html", article, root_prefix=""),
        encoding="utf-8",
    )
    return True


def render_landing_page(books: list[BookMeta], has_intro: bool) -> str:
    rows: list[str] = []
    if has_intro:
        rows.append(
            '<tr><td><a href="introduction.html">Introduction &amp; Architecture</a></td>'
            '<td class="kind-cell">Overview</td>'
            '<td class="covers-cell">How Engine, Harness, and Runvil apps fit together</td></tr>'
        )
    for b in books:
        rows.append(
            f'<tr><td><a href="{html.escape(b.slug)}/index.html">{html.escape(b.title)}</a></td>'
            f'<td class="kind-cell">Guide ({len(b.chapters)})</td>'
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

    quick_links = []
    if has_intro:
        quick_links.append('<a class="led-pill" href="introduction.html"><span class="led"></span>Architecture Intro</a>')
    for b in books:
        quick_links.append(f'<a class="led-pill" href="{html.escape(b.slug)}/index.html"><span class="led"></span>{html.escape(b.nav_label)}</a>')

    copy_icon = (
        '<svg class="rv-icon-copy" width="15" height="15" viewBox="0 0 22 22" fill="none" aria-hidden="true">'
        '<rect x="8" y="3" width="11" height="11" rx="2.2" stroke="currentColor" stroke-width="1.8"/>'
        '<path d="M5 7v10a2.2 2.2 0 0 0 2.2 2.2h10" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>'
        "</svg>"
        '<svg class="rv-icon-check" width="15" height="15" viewBox="0 0 22 22" fill="none" aria-hidden="true">'
        '<path d="M4.5 11.5L9 16L17.5 6.5" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"/>'
        "</svg>"
    )

    def render_install_card(label: str, lang: str, cmd: str) -> str:
        escaped_cmd = html.escape(cmd, quote=True)
        return (
            '<div class="rv-install-card">'
            f'<div class="rv-install-label mono"><span>{label}</span>'
            f'<button type="button" class="rv-copy-btn" data-copy="{escaped_cmd}" aria-label="Copy command" title="Copy command">'
            f"{copy_icon}</button></div>"
            f'<pre class="rv-install-pre mono"><code class="language-{lang}">{html.escape(cmd)}</code></pre>'
            "</div>"
        )

    install_cards_html = "\n        ".join(
        (
            render_install_card("Windows &middot; PowerShell", "powershell", "irm https://runvil.org/install.ps1 | iex"),
            render_install_card("macOS &middot; zsh", "zsh", "curl -fsSL https://runvil.org/install.sh | sh"),
            render_install_card("Linux &middot; bash", "bash", "curl -fsSL https://runvil.org/install.sh | sh"),
        )
    )

    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Runvil - Five tools. One prompt format.</title>
{render_site_metadata("Runvil")}
<link rel="stylesheet" href="style.css">
</head>
<body class="rv-landing">
<div class="rv-wash" aria-hidden="true"></div>
<div class="wrap">
  <header class="topbar">
    <div class="brand mono"><span class="led"></span><span>runvil</span><span class="brand-sub">/ suite</span></div>
    <nav class="mono">
      <a href="#suite">apps</a>
      <a href="#assistant">assistant</a>
      <a href="#workshop">workshop</a>
      <a href="#nexus">nexus</a>
      <a href="#teachpad">teachpad</a>
      <a href="#agent">agent cli</a>
      <a href="#reference">guides</a>
      <a class="nav-accent" href="https://github.com/cppalliance/runvil">github &rarr;</a>
    </nav>
  </header>

  <section class="rv-hero rv-hero-wide">
    <div class="rv-hero-top">
      <div class="rv-hero-text">
        <h1>Deterministic prompting engine.</h1>
        <p class="rv-lead">
          One unified installer for the entire Runvil desktop ecosystem - Assistant, Workshop, TeachPad, and the Runvil Agent CLI - plus Nexus for self-hosted team reviews.
        </p>
      </div>
      <div id="install-suite" class="rv-hero-dl">
        <a id="suite-dl-link" class="rv-dl-btn rv-dl-suite" href="https://github.com/cppalliance/runvil/releases/tag/suite-nightly">
          <img class="rv-img-desktop" src="assets/suite-download-button.jpg" alt="Download Runvil Suite installer">
          <img class="rv-img-mobile" src="assets/suite-mobile-button.jpg" alt="Download Runvil Suite installer">
        </a>
        <div class="rv-dl-sub mono">
          <span id="suite-dl-platform">Windows &middot; macOS &middot; Linux</span>
          <span>&middot;</span>
          <a href="https://github.com/cppalliance/runvil/releases/tag/suite-nightly">All platforms</a>
        </div>
      </div>
    </div>
    <div class="rv-fan-frame">
      <img src="assets/teachpad-hero-ipad.jpg" alt="TeachPad running on an iPad on an oak desk beside a stylus, potted plant, and pen cup">
    </div>
    <div class="rv-hero-actions">
      <a class="rv-btn rv-btn-amber" href="#suite">Explore the apps</a>
      <a class="rv-btn rv-btn-ghost" href="#agent">Install Agent CLI only</a>
      <a class="rv-btn rv-btn-ghost" href="#reference">Read the guides</a>
    </div>
    <div class="pill-row mono">
      {"".join(quick_links)}
    </div>
  </section>

  <!-- Four alternating app rows -->
  <section id="suite" class="rv-rows">
    <div class="rv-section-head">
      <div>
        <div class="sec-label mono">THE RUNVIL ECOSYSTEM</div>
        <h2>Four apps, one unified suite</h2>
      </div>
    </div>

    <!-- 01: Assistant (Text LEFT / Image RIGHT) -->
    <article id="assistant" class="rv-row rv-row-flip">
      <div class="rv-row-media">
        <img src="assets/assistant-window-tilted.jpg" alt="Runvil Assistant thread-first conversation workspace in a tilted dark-glass window">
      </div>
      <div class="rv-row-copy">
        <div class="rv-row-kicker mono">01 &middot; THREAD-FIRST WORKSPACE</div>
        <h3>Runvil Assistant</h3>
        <p class="rv-row-lead">
          A focused, thread-first desktop workspace built around parallel conversation threads and tool use instead of a full project tree and code editor.
        </p>
        <ul class="rv-bullets">
          <li><strong>Concurrent threads</strong> - run independent chats side by side with durable per-chat journals and clean recovery on reload.</li>
          <li><strong>Queue and steer</strong> - queue follow-ups with attachments, redirect active turns mid-flight, and quote passages straight into your next message.</li>
          <li><strong>Local Files preview</strong> - inspect Markdown, images, and unified diffs locally with <code class="mono accent-code">@</code> mentions and explicit approval cards.</li>
        </ul>
        <div class="rv-row-meta mono">
          <span class="rv-tag rv-tag-amb">Thread-first</span>
          <span class="rv-tag">Win &middot; macOS &middot; Linux</span>
          <span class="rv-included-pill">Included in Runvil Suite</span>
        </div>
      </div>
    </article>

    <!-- 02: Workshop (Image LEFT / Text RIGHT) -->
    <article id="workshop" class="rv-row">
      <div class="rv-row-media">
        <img src="assets/workshop-window-tilted.jpg" alt="Runvil Workshop Rust desktop IDE in a tilted dark-glass window">
      </div>
      <div class="rv-row-copy">
        <div class="rv-row-kicker mono">02 &middot; RUST DESKTOP IDE</div>
        <h3>Runvil Workshop</h3>
        <p class="rv-row-lead">
          A fast, native Rust IDE inspired by Visual Studio Code with a built-in agent window sitting directly beside your files and editor.
        </p>
        <ul class="rv-bullets">
          <li><strong>Project-oriented workspace</strong> - open folders, multi-tab CodeMirror editing, splits, search, and confined <code class="mono accent-code">.rvwork</code> workspaces.</li>
          <li><strong>Agent beside the code</strong> - five statically linked Plugins (<code class="mono accent-code">std</code>, <code class="mono accent-code">web</code>, <code class="mono accent-code">terminal</code>, <code class="mono accent-code">bashkit</code>, <code class="mono accent-code">mcp</code>) with streaming markdown and tool lines.</li>
          <li><strong>Local dictation built in</strong> - press <code class="mono accent-code">Ctrl+Shift+Space</code> to speak directly into the composer using on-device Whisper and Silero VAD.</li>
        </ul>
        <div class="rv-row-meta mono">
          <span class="rv-tag rv-tag-amb">Desktop IDE</span>
          <span class="rv-tag">Win &middot; macOS &middot; Linux</span>
          <span class="rv-included-pill">Included in Runvil Suite</span>
        </div>
      </div>
    </article>

    <!-- 03: TeachPad (Text LEFT / Image RIGHT) -->
    <article id="teachpad" class="rv-row rv-row-flip">
      <div class="rv-row-media">
        <img src="assets/teachpad-ipad-tilted.jpg" alt="TeachPad interactive lesson and AI tutor in a tilted horizontal iPad">
      </div>
      <div class="rv-row-copy">
        <div class="rv-row-kicker mono">03 &middot; INTERACTIVE LEARNING</div>
        <h3>TeachPad</h3>
        <p class="rv-row-lead">
          A living textbook with a personal AI tutor beside every page. Load self-contained lesson packs and learn any subject at your own pace.
        </p>
        <ul class="rv-bullets">
          <li><strong>Self-contained <code class="mono accent-code">.teachpad</code> packs</strong> - signed, offline-ready lesson archives with field guides, interactive hunts, and multi-form exams.</li>
          <li><strong>Tutor beside the page</strong> - ask questions about the exact section in view and get concise, grounded feedback without leaking answer keys.</li>
          <li><strong>Talk through lessons</strong> - on-device speech-to-text lets you dictate questions naturally while keeping audio private on your machine.</li>
        </ul>
        <div class="rv-row-meta mono">
          <span class="rv-tag rv-tag-amb">Lesson packs</span>
          <span class="rv-tag">Win &middot; macOS &middot; Linux</span>
          <span class="rv-included-pill">Included in Runvil Suite</span>
        </div>
      </div>
    </article>

    <!-- 04: Nexus (Image LEFT / Text RIGHT) -->
    <article id="nexus" class="rv-row">
      <div class="rv-row-media">
        <img src="assets/nexus-window-tilted.jpg" alt="Runvil Nexus team collaboration server in a tilted dark-glass window">
      </div>
      <div class="rv-row-copy">
        <div class="rv-row-kicker mono">04 &middot; TEAM COLLABORATION SERVER</div>
        <h3>Runvil Nexus</h3>
        <p class="rv-row-lead">
          Share the plan before you write the code. A cloud or self-hosted server that turns individual research and review into reusable team judgment.
        </p>
        <ul class="rv-bullets">
          <li><strong>Immutable snapshots</strong> - draft privately in Markdown, publish named revisions, and choose exactly who can read each edition.</li>
          <li><strong>Quoted discussions &amp; DMs</strong> - review plans together with live presence, rounded-rectangle avatars, and persistent threads anchored to the work.</li>
          <li><strong>Built to own</strong> - single-host Docker Compose + Caddy + PostgreSQL 17 with direct OAuth providers, domain rules, and encrypted credentials.</li>
        </ul>
        <div class="rv-row-meta mono">
          <span class="rv-tag rv-tag-amb">Cloud &middot; Self-hosted</span>
          <span class="rv-tag">PostgreSQL 17</span>
        </div>
        <div class="rv-nexus-actions">
          <a class="rv-btn rv-btn-ghost" href="https://77.113.97.90/">Visit Runvil Nexus &rarr;</a>
        </div>
      </div>
    </article>
  </section>

  <!-- 05: Runvil Agent CLI & MCP showcase -->
  <section id="agent" class="rv-agent-panel">
    <div class="rv-agent-top">
      <div>
        <div class="rv-row-kicker mono">05 &middot; CLI &amp; MCP ENGINE</div>
        <h3>Runvil Agent</h3>
        <p class="rv-row-lead">
          Want just the command-line runtime and MCP server without the desktop apps? Pair Markdown prose with sandboxed Lua 5.5 from any terminal, CI pipeline, or existing coding harness.
        </p>
      </div>
      <ul class="rv-bullets">
        <li><strong>Keep your harness</strong> - connect Cursor, Grok Build, Claude Code, or Codex over built-in MCP (<code class="mono accent-code">127.0.0.1:8190/mcp</code>).</li>
        <li><strong>Time-travel debugging</strong> - record runs in SQLite, pause at breakpoints, and prefix-replay edits without paying twice.</li>
        <li><strong>Shared daemon &amp; keyring</strong> - one background broker owns credentials, rate limits, and local endpoints across every Runvil tool.</li>
      </ul>
    </div>

    <div id="install-agent" class="rv-agent-install-wrap">
      <div class="rv-install-head">
        <span class="rv-install-title mono"><span class="led"></span> Install Runvil Agent (Standalone CLI)</span>
        <span class="rv-install-note">Installs <code class="mono accent-code">runvil</code> + <code class="mono accent-code">terminal-sandbox</code> into the same <code class="mono accent-code">bin/</code> directory used by Runvil Suite</span>
      </div>
      <div class="rv-install-grid">
        {install_cards_html}
      </div>
      <div class="rv-agent-install-foot mono">
        <span>Already installing Runvil Suite? Runvil Agent is included automatically.</span>
        <span>Verify checksums via SHA256SUMS &middot; Upgrade safely while running</span>
      </div>
    </div>
  </section>

  <!-- Testimonials -->
  <section id="voices" class="glass-sec rv-quotes-sec">
    <div class="rv-section-head">
      <div>
        <div class="sec-label mono">VOICES &amp; NOTES</div>
        <h2>Built for people who inspect the work</h2>
      </div>
    </div>
    <div class="rv-quotes-grid">
      <blockquote class="rv-quote">
        <p>&ldquo;Stopping a prompt after research, fixing one late line, and replaying the rest without spending another cent completely changed how I iterate.&rdquo;</p>
        <footer>
          <span class="rv-av rv-av-1">MK</span>
          <div><strong>Michael K.</strong><span>Systems engineer</span></div>
        </footer>
      </blockquote>
      <blockquote class="rv-quote">
        <p>&ldquo;I keep Cursor for big refactors and drop Runvil Agent in via MCP whenever a workflow needs repeatable Lua logic instead of a giant fragile prompt.&rdquo;</p>
        <footer>
          <span class="rv-av rv-av-2">AL</span>
          <div><strong>Alice L.</strong><span>Library maintainer</span></div>
        </footer>
      </blockquote>
      <blockquote class="rv-quote">
        <p>&ldquo;Having a calm lesson page on the left and a focused tutor on the right feels nothing like pasting textbook paragraphs into a generic chat box.&rdquo;</p>
        <footer>
          <span class="rv-av rv-av-3">DR</span>
          <div><strong>Devon R.</strong><span>Curriculum author</span></div>
        </footer>
      </blockquote>
    </div>
  </section>

  <!-- Shared Ecosystem Foundation -->
  <section id="foundation" class="glass-sec">
    <div class="sec-label mono">SHARED ACROSS THE ECOSYSTEM</div>
    <h2>One keyring, one model layer, one voice stack</h2>
    <div class="rv-found-grid">
      <div class="rv-found-item">
        <h3>Five model roles</h3>
        <p>Bind <code class="mono accent-code">default</code>, <code class="mono accent-code">strong</code>, <code class="mono accent-code">fast</code>, <code class="mono accent-code">small</code>, and <code class="mono accent-code">creative</code> once across cloud and local endpoints.</p>
      </div>
      <div class="rv-found-item">
        <h3>OS credential store</h3>
        <p>Keys stay inside Windows Credential Manager, macOS Keychain, Linux Secret Service, or an encrypted fallback vault.</p>
      </div>
      <div id="voice" class="rv-found-item">
        <h3>On-device speech-to-text</h3>
        <p>Local Whisper and Silero VAD keep audio on your machine in Workshop and TeachPad, expanding across the suite.</p>
      </div>
      <div class="rv-found-item">
        <h3>Shared Core libraries</h3>
        <p>Built on <code class="mono accent-code">runvil-core</code> context, host, tool, and plugin crates - no hidden cloud lock-in.</p>
      </div>
    </div>
  </section>

  <!-- Docs Directory (preserves existing target/site links) -->
  <section id="reference" class="glass-sec">
    <div class="sec-label mono">DOCUMENTATION</div>
    <h2>Guides and Manuals</h2>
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
    <a href="https://github.com/cppalliance/runvil">github.com/cppalliance/runvil</a>
  </footer>
</div>
<script>
(function () {{
  var BASE = "https://github.com/cppalliance/runvil/releases/download/suite-nightly/";
  var dlLink = document.getElementById("suite-dl-link");
  var dlPlatform = document.getElementById("suite-dl-platform");

  function setSuiteTarget(asset, label) {{
    if (!dlLink || !asset) return;
    dlLink.href = BASE + asset;
    dlLink.title = "Download Runvil Suite for " + label;
    if (dlPlatform) dlPlatform.textContent = label;
  }}

  function detectMacArchFallback() {{
    try {{
      var c = document.createElement("canvas");
      var gl = c.getContext("webgl") || c.getContext("experimental-webgl");
      if (gl) {{
        var dbg = gl.getExtension("WEBGL_debug_renderer_info");
        var ren = dbg ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || "") : "";
        if (/intel|amd|radeon|nvidia/i.test(ren) && !/apple/i.test(ren)) return "x86";
      }}
    }} catch (e) {{}}
    return "arm";
  }}

  function applyPlatform(platform, arch) {{
    var p = String(platform || "").toLowerCase();
    var a = String(arch || "").toLowerCase();
    var ua = String(navigator.userAgent || "").toLowerCase();
    if (/iphone|ipad|ipod|android/.test(ua)) return;
    if (p.indexOf("win") !== -1 || ua.indexOf("windows") !== -1) {{
      setSuiteTarget("Runvil-Suite-Nightly_x64-setup.exe", "Windows x64");
    }} else if (p.indexOf("mac") !== -1 || ua.indexOf("mac os") !== -1) {{
      var isIntel = a ? (a.indexOf("x86") !== -1 || a.indexOf("64") !== -1 && a.indexOf("arm") === -1) : (detectMacArchFallback() === "x86");
      if (isIntel) {{
        setSuiteTarget("Runvil-Suite-Nightly_x64-setup.dmg", "macOS Intel");
      }} else {{
        setSuiteTarget("Runvil-Suite-Nightly_aarch64-setup.dmg", "macOS Apple Silicon");
      }}
    }} else if (p.indexOf("linux") !== -1 || ua.indexOf("linux") !== -1) {{
      var isArm = /arm|aarch64/.test(a) || /aarch64|arm64/.test(ua) || /aarch64|arm64/.test(String(navigator.platform || "").toLowerCase());
      if (isArm) {{
        setSuiteTarget("Runvil-Suite-Nightly_aarch64-setup.run", "Linux ARM64");
      }} else {{
        setSuiteTarget("Runvil-Suite-Nightly_amd64-setup.run", "Linux x64");
      }}
    }}
  }}

  if (dlLink) {{
    if (navigator.userAgentData && navigator.userAgentData.getHighEntropyValues) {{
      navigator.userAgentData.getHighEntropyValues(["platform", "architecture"]).then(
        function (v) {{ applyPlatform(v.platform || navigator.platform, v.architecture); }},
        function () {{ applyPlatform(navigator.platform, ""); }}
      );
    }} else {{
      applyPlatform(navigator.platform, "");
    }}
  }}

  function fallbackCopy(text) {{
    var ta = document.createElement("textarea");
    ta.value = text;
    ta.setAttribute("readonly", "");
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    try {{ document.execCommand("copy"); }} finally {{ document.body.removeChild(ta); }}
  }}
  var timers = new WeakMap();
  document.querySelectorAll(".rv-copy-btn").forEach(function (btn) {{
    btn.addEventListener("click", function () {{
      var text = btn.getAttribute("data-copy") || "";
      var markCopied = function () {{
        btn.setAttribute("data-copied", "true");
        btn.setAttribute("aria-label", "Copied");
        btn.setAttribute("title", "Copied");
        var prev = timers.get(btn);
        if (prev) clearTimeout(prev);
        timers.set(btn, setTimeout(function () {{
          btn.removeAttribute("data-copied");
          btn.setAttribute("aria-label", "Copy command");
          btn.setAttribute("title", "Copy command");
          timers.delete(btn);
        }}, 5000));
      }};
      if (navigator.clipboard && navigator.clipboard.writeText) {{
        navigator.clipboard.writeText(text).then(markCopied, function () {{
          fallbackCopy(text);
          markCopied();
        }});
      }} else {{
        fallbackCopy(text);
        markCopied();
      }}
    }});
  }});
}})();
</script>
</body>
</html>
"""


def collect_ids(html_text: str) -> set[str]:
    return set(re.findall(r'\bid="([^"]+)"', html_text))


def check_links(site: Path) -> None:
    html_pages = sorted(site.rglob("*.html"))

    ids_cache: dict[Path, set[str]] = {}
    broken: list[str] = []

    for page in html_pages:
        ids_cache[page] = collect_ids(page.read_text(encoding="utf-8"))

    for page in html_pages:
        rel_page = page.relative_to(site).as_posix()
        text = page.read_text(encoding="utf-8")
        for attr in ("href", "src"):
            for m in re.finditer(rf'{attr}="([^"]+)"', text):
                target = m.group(1)
                if target.startswith(IGNORED_PREFIXES):
                    continue
                before_frag, _, frag = target.partition("#")
                path_part, _, _ = before_frag.partition("?")
                resolved = (page.parent / path_part).resolve() if path_part else page.resolve()
                try:
                    resolved.relative_to(site.resolve())
                except ValueError:
                    broken.append(f"{rel_page}: {target} (leaves site root)")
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


def copy_installer_scripts(root: Path, out_site: Path) -> None:
    for name in INSTALLER_SCRIPTS:
        src = root / name
        if not src.is_file():
            raise RuntimeError(f"site: missing installer script {src}")
        shutil.copy2(src, out_site / name)


def build_site(
    root: Path,
    docs_root: Path,
    core_root: Path | None,
    out_site: Path,
    *,
    agent_root: Path | None = None,
    plugin_std_root: Path | None = None,
    plugin_web_root: Path | None = None,
    plugin_mcp_root: Path | None = None,
    plugin_rag_root: Path | None = None,
    plugin_urls_root: Path | None = None,
) -> Path:
    guide_dir = root / "site"
    docs_src = docs_root / "src"
    if not docs_src.is_dir():
        raise RuntimeError(f"site: {docs_src} is not a directory")

    if out_site.exists():
        shutil.rmtree(out_site)
    out_site.mkdir(parents=True, exist_ok=True)

    docs_books: dict[str, BookMeta] = {}
    for slug, part, title, desc in DOCS_BOOKS:
        meta = read_docs_book(docs_src, slug, part, title, desc)
        if meta is not None:
            docs_books[slug] = meta

    books: list[BookMeta] = []
    if "language" in docs_books:
        books.append(docs_books["language"])
    cli_book = read_cli_book(agent_root, core_root=core_root)
    if cli_book is not None:
        books.append(cli_book)
    ref_book = read_reference_book(
        core_root, plugin_std_root, plugin_web_root, plugin_urls_root, plugin_mcp_root, plugin_rag_root
    )
    if ref_book is not None:
        books.append(ref_book)
    # Delete obsolete books from target/site/ right away (we'll rebuild agent/ and language/ when the two subagents finish)

    has_intro = write_introduction(out_site, docs_src, books)

    for book in books:
        write_book(out_site, book, books, has_intro=has_intro)

    shutil.copytree(guide_dir / "landing", out_site, dirs_exist_ok=True)
    copy_installer_scripts(root, out_site)
    (out_site / "index.html").write_text(render_landing_page(books, has_intro), encoding="utf-8")

    check_links(out_site)
    return out_site


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Build the Runvil static documentation site.")
    parser.add_argument("--out", default=None, help="Output directory (default: <repo>/target/site).")
    parser.add_argument(
        "--landing-only",
        action="store_true",
        help="Rebuild only landing index.html and static landing assets using any existing books in --out.",
    )
    args = parser.parse_args(argv)

    root = Path(__file__).resolve().parent.parent
    out_site = Path(args.out).resolve() if args.out else root / "target" / "site"

    if args.landing_only:
        guide_dir = root / "site"
        guides_src = guide_dir / "guides"
        out_site.mkdir(parents=True, exist_ok=True)
        shutil.copytree(guide_dir / "landing", out_site, dirs_exist_ok=True)
        copy_installer_scripts(root, out_site)
        books: list[BookMeta] = []
        for slug, part_title, title, desc in DOCS_BOOKS:
            meta = read_docs_book(guides_src, slug, part_title, title, desc)
            if meta is not None:
                books.append(meta)
        for book in books:
            write_book(out_site, book, books, has_intro=False)
        (out_site / "index.html").write_text(render_landing_page(books, False), encoding="utf-8")
        check_links(out_site)
        print(f"site: built landing + {len(books)} local guide(s) in {out_site}")
        return 0

    docs_root = optional_checkout(root, DOCS_VAR, "runvil-docs", None) or checkout_root(DOCS_VAR, "runvil-docs", None)

    core_root = optional_checkout(root, CORE_VAR, "runvil-core", None)

    def nested_or_env(var: str, rel: str, sibling: str) -> Path | None:
        explicit = optional_checkout(root, var, sibling, None)
        if explicit is not None:
            return explicit
        if core_root is not None:
            candidate = core_root / rel
            if candidate.is_dir():
                return candidate
        return None

    agent_root = nested_or_env(AGENT_VAR, "crates-apps/agent", "runvil-agent")
    plugin_std_root = nested_or_env(PLUGIN_STD_VAR, "crates-plugins/std", "runvil-plugin-std")
    plugin_mcp_root = nested_or_env(PLUGIN_MCP_VAR, "crates-plugins/mcp", "runvil-plugin-mcp")
    plugin_rag_root = nested_or_env(PLUGIN_RAG_VAR, "crates-plugins/rag", "runvil-plugin-rag")
    plugin_web_root = nested_or_env(PLUGIN_WEB_VAR, "crates-plugins/web", "runvil-plugin-web")
    plugin_urls_root = nested_or_env(PLUGIN_URLS_VAR, "crates-plugins/urls", "runvil-plugin-urls")

    out_site = Path(args.out).resolve() if args.out else root / "target" / "site"
    built = build_site(
        root,
        docs_root,
        core_root,
        out_site,
        agent_root=agent_root,
        plugin_std_root=plugin_std_root,
        plugin_web_root=plugin_web_root,
        plugin_mcp_root=plugin_mcp_root,
        plugin_rag_root=plugin_rag_root,
        plugin_urls_root=plugin_urls_root,
    )
    print(f"site: built {built}")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        print(exc, file=sys.stderr)
        raise SystemExit(1)
