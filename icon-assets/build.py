#!/usr/bin/env python3
"""Rebuild the Runvil suite SVG masters, Windows multi-size .ico files, and macOS squircle PNGs.

Requires: pymupdf, pillow
Usage:    python icon-assets/build.py
"""

from __future__ import annotations

import io
import math
import shutil
import struct
from pathlib import Path

import pymupdf
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter

HERE = Path(__file__).resolve().parent
MAC_DIR = HERE / "macos"
INSTALLER_DIR = HERE / "installer"
DESERT_BG = HERE / "desert-city.jpg"

ICO_SIZES = [256, 128, 64, 48, 32, 24, 16]
FAVICON_SIZES = [48, 32, 16]
ICNS_ENTRIES = [
    (b"icp4", 16),
    (b"icp5", 32),
    (b"icp6", 64),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic09", 512),
    (b"ic10", 1024),
]

# Shared Runvil dark-glass palette (from media-kit/style-system.md)
BG_TOP = "#23252c"
BG_BOT = "#121317"
BORDER = "#3d404c"
AMBER = "#ebb062"
AMBER_HI = "#f8d396"
CREAM = "#f5ecdd"
STEEL = "#9fa4b0"


def wrap_tile_svg(inner: str, id_prefix: str) -> str:
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">
  <defs>
    <linearGradient id="{id_prefix}-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="{BG_TOP}"/>
      <stop offset="100%" stop-color="{BG_BOT}"/>
    </linearGradient>
    <linearGradient id="{id_prefix}-glow" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#c4843a" stop-opacity="0"/>
      <stop offset="100%" stop-color="#c4843a" stop-opacity="0.22"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="60" height="60" rx="14" fill="url(#{id_prefix}-bg)"/>
  <rect x="2" y="2" width="60" height="60" rx="14" fill="url(#{id_prefix}-glow)"/>
  <rect x="2.5" y="2.5" width="59" height="59" rx="13.5" fill="none" stroke="{BORDER}" stroke-width="1"/>
  {inner}
</svg>
'''


def svg_masters() -> dict[str, str]:
    workshop = wrap_tile_svg(
        f'''
  <path d="M22 20 L10 32 L22 44" fill="none" stroke="{CREAM}" stroke-width="5.6" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M42 20 L54 32 L42 44" fill="none" stroke="{CREAM}" stroke-width="5.6" stroke-linecap="round" stroke-linejoin="round"/>
  <line x1="36" y1="16" x2="28" y2="48" stroke="{AMBER}" stroke-width="5.6" stroke-linecap="round"/>
''',
        "workshop-code",
    )

    assistant = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">
  <defs>
    <linearGradient id="at-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#282a32"/>
      <stop offset="100%" stop-color="#101114"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="60" height="60" rx="14" fill="url(#at-bg)"/>
  <rect x="2.5" y="2.5" width="59" height="59" rx="13.5" fill="none" stroke="{BORDER}" stroke-width="1"/>
  <!-- Back amber bubble -->
  <path d="M25.5 9.5 H47 A6 6 0 0 1 53 15.5 V29.5 A6 6 0 0 1 47 35.5 H44 V41.5 L37 35.5 H25.5 A6 6 0 0 1 19.5 29.5 V15.5 A6 6 0 0 1 25.5 9.5 Z"
        fill="{AMBER}" stroke="#101114" stroke-width="1.6" stroke-linejoin="round"/>
  <!-- Front cream bubble with taller notch-free tail -->
  <path d="M17.5 18.5 H39 A6 6 0 0 1 45 24.5 V38.5 A6 6 0 0 1 39 44.5 H30.5 L16 55.5 L17.5 44.5 A6 6 0 0 1 11.5 38.5 V24.5 A6 6 0 0 1 17.5 18.5 Z"
        fill="{CREAM}" stroke="#0a0b0e" stroke-width="3.4" stroke-linejoin="round"/>
  <rect x="18" y="26" width="19.5" height="3.6" rx="1.8" fill="#23211f" opacity="0.82"/>
  <rect x="18" y="33" width="13" height="3.6" rx="1.8" fill="#c4843a"/>
</svg>
'''

    nexus = wrap_tile_svg(
        f'''
  <line x1="20" y1="20" x2="43" y2="32" stroke="{CREAM}" stroke-width="6" stroke-linecap="round"/>
  <line x1="20" y1="44" x2="43" y2="32" stroke="{CREAM}" stroke-width="6" stroke-linecap="round"/>
  <line x1="20" y1="20" x2="20" y2="44" stroke="{CREAM}" stroke-width="6" stroke-linecap="round"/>
  <circle cx="20" cy="20" r="7.5" fill="{CREAM}"/>
  <circle cx="20" cy="44" r="7.5" fill="{CREAM}"/>
  <circle cx="43" cy="32" r="9.5" fill="{AMBER}"/>
''',
        "r3-nexus",
    )

    teachpad = wrap_tile_svg(
        f'''
  <rect x="9" y="16" width="46" height="32" rx="6" fill="#ffffff"/>
  <path d="M39 16 H49 A6 6 0 0 1 55 22 V42 A6 6 0 0 1 49 48 H39 Z" fill="{AMBER}"/>
  <line x1="39" y1="16" x2="39" y2="48" stroke="#121316" stroke-width="3"/>
  <path d="M27 16 H35 V32 L31 28 L27 32 Z" fill="{AMBER}"/>
  <rect x="43" y="23" width="8" height="4" rx="2" fill="#121316"/>
  <rect x="43" y="31" width="8" height="4" rx="2" fill="#121316"/>
  <rect x="43" y="39" width="8" height="4" rx="2" fill="{CREAM}"/>
''',
        "r3-teachpad",
    )

    return {
        "workshop": workshop,
        "assistant": assistant,
        "nexus": nexus,
        "teachpad": teachpad,
    }


def render_svg_path(path: Path, size: int) -> Image.Image:
    doc = pymupdf.open(str(path))
    page = doc[0]
    pix = page.get_pixmap(matrix=pymupdf.Matrix(size / page.rect.width, size / page.rect.height), alpha=True)
    return Image.frombytes("RGBA", (pix.width, pix.height), pix.samples)


def make_rounded_mask(size: int, radius: float) -> Image.Image:
    ss = 4
    scaled = size * ss
    mask = Image.new("L", (scaled, scaled), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, scaled - 1, scaled - 1], radius=radius * ss, fill=255)
    return mask.resize((size, size), Image.Resampling.LANCZOS)


def make_squircle_mask(size: int) -> Image.Image:
    ss = 4
    scaled = size * ss
    cx = cy = scaled / 2.0
    a = b = scaled / 2.0
    n = 4.6
    pts = []
    for i in range(360):
        t = 2.0 * math.pi * i / 360.0
        ct, st = math.cos(t), math.sin(t)
        x = cx + a * (1 if ct >= 0 else -1) * (abs(ct) ** (2.0 / n))
        y = cy + b * (1 if st >= 0 else -1) * (abs(st) ** (2.0 / n))
        pts.append((x, y))
    mask = Image.new("L", (scaled, scaled), 0)
    ImageDraw.Draw(mask).polygon(pts, fill=255)
    return mask.resize((size, size), Image.Resampling.LANCZOS)


def make_desert_tile(size: int, rounded: bool = True) -> Image.Image:
    bg = Image.open(DESERT_BG).convert("RGBA")
    _, bh = bg.size
    tile = bg.crop((0, 0, bh, bh)).resize((size, size), Image.Resampling.LANCZOS)
    if not rounded:
        return tile
    pad = int(round(size * (2.0 / 64.0)))
    inner = size - 2 * pad
    inner_tile = tile.resize((inner, inner), Image.Resampling.LANCZOS)
    mask = make_rounded_mask(inner, inner * (14.0 / 60.0))
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    out.paste(inner_tile, (pad, pad), mask)
    rim = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    ImageDraw.Draw(rim).rounded_rectangle(
        [pad, pad, size - pad - 1, size - pad - 1],
        radius=inner * (14.0 / 60.0),
        outline=(180, 125, 62, 110),
        width=max(1, size // 64),
    )
    return Image.alpha_composite(out, rim)


def make_runvil_frame(size: int, runner_im: Image.Image, small_im: Image.Image) -> Image.Image:
    hand_16 = HERE / "runvil-16.png"
    if size == 16 and hand_16.is_file():
        with Image.open(hand_16) as im:
            frame = im.convert("RGBA")
        if frame.size != (16, 16):
            frame = frame.resize((16, 16), Image.Resampling.LANCZOS)
        return frame
    tile = make_desert_tile(size, rounded=True)
    mascot_src = small_im if size <= 24 else runner_im
    scale_ratio = 0.88 if size <= 24 else 0.90
    ms = max(1, int(round(size * scale_ratio)))
    mascot = mascot_src.resize((ms, ms), Image.Resampling.LANCZOS)
    ox = (size - ms) // 2
    oy = (size - ms) // 2 + (0 if size <= 24 else int(round(size * 0.01)))
    tile.alpha_composite(mascot, (ox, oy))
    return tile


def make_macos_squircle(tile_1024: Image.Image, size: int = 1024) -> Image.Image:
    inner = int(round(size * (824.0 / 1024.0)))
    pad = (size - inner) // 2
    resized = tile_1024.resize((inner, inner), Image.Resampling.LANCZOS)
    mask = make_squircle_mask(inner)
    sq = Image.new("RGBA", (inner, inner), (0, 0, 0, 0))
    sq.paste(resized, (0, 0), mask)

    rim = Image.new("RGBA", (inner, inner), (0, 0, 0, 0))
    ImageDraw.Draw(rim).rounded_rectangle(
        [1, 1, inner - 2, inner - 2],
        radius=int(inner * 0.22),
        outline=(255, 255, 255, 38),
        width=max(1, inner // 256),
    )
    sq = Image.alpha_composite(sq, rim)

    canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    sh_alpha = mask.point(lambda p: int(p * 0.42))
    sh = Image.new("RGBA", (inner, inner), (0, 0, 0, 255))
    sh.putalpha(sh_alpha)
    sh_canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    sh_canvas.paste(sh, (pad, pad + int(round(size * 0.018))))
    sh_canvas = sh_canvas.filter(ImageFilter.GaussianBlur(radius=size * 0.022))

    canvas = Image.alpha_composite(canvas, sh_canvas)
    canvas.alpha_composite(sq, (pad, pad))
    return canvas


def make_favicon_frame(size: int, small_im: Image.Image) -> Image.Image:
    """Fine-tuned browser favicon frame: legless mascot, boosted contrast, radius-3@16px rounded mask."""
    bg = make_desert_tile(size, rounded=False)
    bg = ImageEnhance.Brightness(bg).enhance(0.88 if size <= 16 else 0.94)
    bg = ImageEnhance.Contrast(bg).enhance(1.12)

    scale_ratio = 0.96 if size <= 16 else 0.92
    ms = max(1, int(round(size * scale_ratio)))
    mascot = small_im.resize((ms, ms), Image.Resampling.LANCZOS)
    mascot = ImageEnhance.Contrast(mascot).enhance(1.18 if size <= 16 else 1.10)
    if size <= 32:
        mascot = mascot.filter(ImageFilter.UnsharpMask(radius=0.8, percent=135 if size <= 16 else 100, threshold=2))

    ox = (size - ms) // 2
    oy = (size - ms) // 2
    frame = bg.copy()
    frame.alpha_composite(mascot, (ox, oy))

    # Proportional radius-3 rounded rect mask at 16px (3px@16, 6px@32, 9px@48)
    radius = size * (3.0 / 16.0)
    mask = make_rounded_mask(size, radius)
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    out.paste(frame, (0, 0), mask)
    return out


def save_multi_ico(frames_by_size: dict[int, Image.Image], out_path: Path) -> None:
    ordered = [frames_by_size[sz] for sz in ICO_SIZES]
    ordered[0].save(str(out_path), format="ICO", append_images=ordered[1:])


def save_icns(image_by_size: dict[int, Image.Image], out_path: Path) -> None:
    chunks = []
    for ostype, size in ICNS_ENTRIES:
        buf = io.BytesIO()
        image_by_size[size].save(buf, format="PNG")
        data = buf.getvalue()
        chunks.append(ostype + struct.pack(">I", 8 + len(data)) + data)
    body = b"".join(chunks)
    out_path.write_bytes(b"icns" + struct.pack(">I", 8 + len(body)) + body)


def main() -> None:
    MAC_DIR.mkdir(parents=True, exist_ok=True)
    INSTALLER_DIR.mkdir(parents=True, exist_ok=True)

    # 1. Write SVG masters
    for name, svg_text in svg_masters().items():
        (HERE / f"{name}.svg").write_text(svg_text, encoding="utf-8")

    # 2. Export Runvil ICO (desert bg; runner >=32px, small <=24px) and macOS squircle PNG
    runner_im = Image.open(HERE / "runvil-runner.png").convert("RGBA")
    small_im = Image.open(HERE / "runvil-small.png").convert("RGBA")
    runvil_frames = {sz: make_runvil_frame(sz, runner_im, small_im) for sz in ICO_SIZES}
    save_multi_ico(runvil_frames, HERE / "runvil.ico")

    favicon_frames = [make_favicon_frame(sz, small_im) for sz in FAVICON_SIZES]
    favicon_frames[0].save(str(HERE / "favicon.ico"), format="ICO", append_images=favicon_frames[1:])

    desert_full = make_desert_tile(1024, rounded=False)
    ms = int(round(1024 * 0.86))
    mascot = runner_im.resize((ms, ms), Image.Resampling.LANCZOS)
    desert_full.alpha_composite(mascot, ((1024 - ms) // 2, (1024 - ms) // 2))
    runvil_mac = make_macos_squircle(desert_full, 1024)
    runvil_mac.save(MAC_DIR / "runvil-1024.png")

    # Small legless desert squircle for the 16px ICNS entry
    desert_small = make_desert_tile(1024, rounded=False)
    ms_small = int(round(1024 * 0.86))
    mascot_small = small_im.resize((ms_small, ms_small), Image.Resampling.LANCZOS)
    desert_small.alpha_composite(mascot_small, ((1024 - ms_small) // 2, (1024 - ms_small) // 2))
    runvil_mac_small = make_macos_squircle(desert_small, 1024)

    # 3. Export ICO and macOS squircle PNG for SVG-based products
    for name in ("workshop", "assistant", "nexus", "teachpad"):
        svg_path = HERE / f"{name}.svg"
        frames = {sz: render_svg_path(svg_path, sz) for sz in ICO_SIZES}
        save_multi_ico(frames, HERE / f"{name}.ico")

        doc = pymupdf.open(str(svg_path))
        page = doc[0]
        zoom = 1024.0 / 56.0
        pix = page.get_pixmap(matrix=pymupdf.Matrix(zoom, zoom), alpha=True)
        raw = Image.frombytes("RGBA", (pix.width, pix.height), pix.samples)
        ox = (raw.width - 1024) // 2
        oy = (raw.height - 1024) // 2
        cropped = raw.crop((ox, oy, ox + 1024, oy + 1024))
        make_macos_squircle(cropped, 1024).save(MAC_DIR / f"{name}-1024.png")

    # 4. Export suite installer directory matching crates/build-suite/src/main/stage.rs
    shutil.copy2(HERE / "runvil.ico", INSTALLER_DIR / "icon.ico")
    runvil_frames[256].save(INSTALLER_DIR / "icon.png")
    icns_frames = {
        sz: (runvil_mac_small if sz <= 24 else runvil_mac).resize((sz, sz), Image.Resampling.LANCZOS)
        for _, sz in ICNS_ENTRIES
    }
    save_icns(icns_frames, INSTALLER_DIR / "icon.icns")
    render_svg_path(HERE / "workshop.svg", 256).save(INSTALLER_DIR / "runvil-workshop.png")
    render_svg_path(HERE / "assistant.svg", 256).save(INSTALLER_DIR / "runvil-assistant.png")
    render_svg_path(HERE / "teachpad.svg", 256).save(INSTALLER_DIR / "teachpad.png")

    print(f"Rebuilt all assets in {HERE}")


if __name__ == "__main__":
    main()
