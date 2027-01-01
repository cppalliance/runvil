"""Render five flat dark-glass tilted product window images for alternating landing rows.

Uses real/enriched app captures from site/landing/assets/ with exact media-kit styling:
- Near-black dot-grid void (#0e0f12)
- Broad diagonal linear amber wash anchored at bottom-right across ~2/3 of the frame
- Razor-thin flat 1px window border (no thick slab edge) + soft drop shadow
- 3 right-closer tilts (for left-column rows: Agent, Assistant, Nexus)
- 2 left-closer tilts (for right-column rows: Workshop, TeachPad)
"""
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ASSETS = Path(__file__).resolve().parent / "landing" / "assets"

VOID = (14, 15, 18)
DOT = (29, 31, 38)
AMBER_GLOW = (196, 132, 58)
AMBER = (235, 176, 98)
WIN_BG = (23, 24, 27)
EDGE = (74, 78, 90)
HAIRLINE = (53, 55, 63)
INK = (245, 236, 221)
MUTED = (159, 164, 176)
GREEN = (87, 223, 82)


def find_coeffs(dst_quad, src_quad):
    matrix = []
    for p1, p2 in zip(dst_quad, src_quad):
        matrix.append([p1[0], p1[1], 1, 0, 0, 0, -p2[0] * p1[0], -p2[0] * p1[1]])
        matrix.append([0, 0, 0, p1[0], p1[1], 1, -p2[1] * p1[0], -p2[1] * p1[1]])
    A = np.matrix(matrix, dtype=float)
    B = np.array(dst_quad if False else src_quad).reshape(8)
    res = np.dot(np.linalg.inv(A.T * A) * A.T, B)
    return np.array(res).reshape(8)


def font(size: int, bold: bool = False, mono: bool = False):
    if mono:
        cands = [r"C:\Windows\Fonts\cascadiacode.ttf", r"C:\Windows\Fonts\consola.ttf"]
    elif bold:
        cands = [r"C:\Windows\Fonts\segoeuib.ttf", r"C:\Windows\Fonts\arialbd.ttf"]
    else:
        cands = [r"C:\Windows\Fonts\segoeui.ttf", r"C:\Windows\Fonts\arial.ttf"]
    for p in cands:
        if Path(p).exists():
            return ImageFont.truetype(p, size)
    return ImageFont.load_default()


def make_backdrop(w: int, h: int) -> Image.Image:
    xs = np.linspace(0.0, 1.0, w, dtype=np.float32)[None, :]
    ys = np.linspace(0.0, 1.0, h, dtype=np.float32)[:, None]
    diag = np.clip((0.55 * xs + 0.45 * ys - 0.34) / 0.66, 0.0, 1.0)
    strength = (diag ** 1.15) * 0.24
    bg = np.empty((h, w, 4), dtype=np.uint8)
    for c in range(3):
        bg[:, :, c] = np.clip(VOID[c] * (1.0 - strength) + AMBER_GLOW[c] * strength, 0, 255).astype(np.uint8)
    bg[:, :, 3] = 255
    canvas = Image.fromarray(bg, mode="RGBA")
    dd = ImageDraw.Draw(canvas)
    for y in range(18, h, 30):
        for x in range(18, w, 30):
            dd.ellipse([x - 1, y - 1, x + 1, y + 1], fill=DOT + (255,))
    return canvas


def build_tilted_window(slug: str, badge: str, src_path: Path, out_path: Path, tilt: str, fit: str = "cover") -> None:
    W, H = 1600, 1000
    S = 2
    cw, ch = 1280 * S, 810 * S
    hdr_h = 56 * S
    rad = 22 * S

    flat = Image.new("RGBA", (cw, ch), (0, 0, 0, 0))
    mask = Image.new("L", (cw, ch), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, cw - 1, ch - 1], radius=rad, fill=255)

    body = Image.new("RGBA", (cw, ch), WIN_BG + (255,))
    d = ImageDraw.Draw(body)
    d.rectangle([0, 0, cw, hdr_h], fill=(18, 19, 23, 255))
    d.line([(0, hdr_h), (cw, hdr_h)], fill=HAIRLINE + (255,), width=2 * S)
    d.ellipse([24 * S, 21 * S, 38 * S, 35 * S], fill=GREEN + (255,))
    f_m = font(21 * S, mono=True)
    d.text((54 * S, 16 * S), "runvil / ", fill=INK + (255,), font=f_m)
    rw = d.textlength("runvil / ", font=f_m)
    d.text((54 * S + rw, 16 * S), slug, fill=AMBER + (255,), font=f_m)
    f_b = font(16 * S, True)
    bw = d.textlength(badge, font=f_b) + 26 * S
    bx = cw - bw - 20 * S
    d.rounded_rectangle([bx, 13 * S, bx + bw, 43 * S], radius=15 * S, fill=(32, 34, 40, 255), outline=AMBER + (150,), width=2)
    d.text((bx + 13 * S, 18 * S), badge, fill=AMBER + (255,), font=f_b)

    iw, ih = cw, ch - hdr_h
    with Image.open(src_path) as src:
        src = src.convert("RGBA")
        if fit == "contain":
            tile = Image.new("RGBA", (iw, ih), (15, 16, 20, 255))
            scale = min(iw / src.width, ih / src.height)
            nw, nh = int(src.width * scale), int(src.height * scale)
            src = src.resize((nw, nh), Image.Resampling.LANCZOS)
            tile.paste(src, ((iw - nw) // 2, (ih - nh) // 2))
            body.paste(tile, (0, hdr_h))
        else:
            sar = src.width / src.height
            dar = iw / ih
            if sar > dar:
                nw = int(src.height * dar)
                dx = (src.width - nw) // 2
                src = src.crop((dx, 0, dx + nw, src.height))
            else:
                nh = int(src.width / dar)
                dy = (src.height - nh) // 2
                src = src.crop((0, dy, src.width, dy + nh))
            src = src.resize((iw, ih), Image.Resampling.LANCZOS)
            body.paste(src, (0, hdr_h))

    flat.paste(body, (0, 0), mask)
    ImageDraw.Draw(flat).rounded_rectangle([2, 2, cw - 3, ch - 3], radius=rad, outline=EDGE + (235,), width=3 * S)

    # Subtle perspective warp (razor-thin flat UI, zero thick slab edge)
    src_quad = [(0, 0), (cw, 0), (cw, ch), (0, ch)]
    if tilt == "right":
        # Right edge closer, left edge recedes gently (3 of 5 windows)
        dst_quad = [(128, 124), (1472, 62), (1472, 938), (128, 876)]
    else:
        # Left edge closer, right edge recedes gently (2 of 5 windows)
        dst_quad = [(128, 62), (1472, 124), (1472, 876), (128, 938)]

    warped = flat.transform((W, H), Image.Transform.PERSPECTIVE, find_coeffs(dst_quad, src_quad), Image.Resampling.BICUBIC)

    # Grounded soft drop shadow matching the warped window shape
    alpha = warped.split()[3]
    sh = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    sh.paste(Image.new("RGBA", (W, H), (0, 0, 0, 195)), (0, 26), alpha)
    sh = sh.filter(ImageFilter.GaussianBlur(30))

    canvas = make_backdrop(W, H)
    canvas.alpha_composite(sh)
    canvas.alpha_composite(warped)
    canvas.convert("RGB").save(out_path, optimize=True)
    print(f"Saved {out_path.name:28s} tilt={tilt:5s} ({out_path.stat().st_size // 1024} KB)")


def build_tilted_ipad(src_path: Path, out_path: Path, tilt: str = "left") -> None:
    """Wrap TeachPad inside a realistic horizontal anodized aluminum iPad frame."""
    W, H = 1600, 1000
    S = 2
    tw, th = 1280 * S, 880 * S
    rad_outer = 54 * S
    rad_bezel = 42 * S
    rad_screen = 22 * S

    flat = Image.new("RGBA", (tw, th), (0, 0, 0, 0))
    d = ImageDraw.Draw(flat)
    # Space-gray aluminum chassis
    d.rounded_rectangle([0, 0, tw - 1, th - 1], radius=rad_outer, fill=(44, 46, 52, 255), outline=(112, 116, 128, 255), width=4 * S)
    # Uniform dark display bezel
    d.rounded_rectangle([14 * S, 14 * S, tw - 14 * S, th - 14 * S], radius=rad_bezel, fill=(10, 11, 13, 255))
    # Centered landscape front camera dot in top bezel
    d.ellipse([tw // 2 - 7 * S, 24 * S, tw // 2 + 7 * S, 38 * S], fill=(42, 48, 60, 255))

    # Inner display glass
    sx1, sy1, sx2, sy2 = 48 * S, 48 * S, tw - 48 * S, th - 48 * S
    iw, ih = sx2 - sx1, sy2 - sy1
    with Image.open(src_path) as src:
        src = src.convert("RGBA")
        sar = src.width / src.height
        dar = iw / ih
        if sar > dar:
            nw = int(src.height * dar)
            dx = (src.width - nw) // 2
            src = src.crop((dx, 0, dx + nw, src.height))
        else:
            nh = int(src.width / dar)
            dy = (src.height - nh) // 2
            src = src.crop((0, dy, src.width, dy + nh))
        src = src.resize((iw, ih), Image.Resampling.LANCZOS)

    smask = Image.new("L", (iw, ih), 0)
    ImageDraw.Draw(smask).rounded_rectangle([0, 0, iw - 1, ih - 1], radius=rad_screen, fill=255)
    flat.paste(src, (sx1, sy1), smask)

    src_quad = [(0, 0), (tw, 0), (tw, th), (0, th)]
    if tilt == "right":
        dst_quad = [(128, 120), (1472, 58), (1472, 942), (128, 880)]
    else:
        dst_quad = [(128, 58), (1472, 120), (1472, 880), (128, 942)]

    warped = flat.transform((W, H), Image.Transform.PERSPECTIVE, find_coeffs(dst_quad, src_quad), Image.Resampling.BICUBIC)
    alpha = warped.split()[3]
    sh = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    sh.paste(Image.new("RGBA", (W, H), (0, 0, 0, 200)), (0, 26), alpha)
    sh = sh.filter(ImageFilter.GaussianBlur(30))

    canvas = make_backdrop(W, H)
    canvas.alpha_composite(sh)
    canvas.alpha_composite(warped)
    canvas.convert("RGB").save(out_path, optimize=True)
    print(f"Saved {out_path.name:28s} tilt={tilt:5s} (iPad frame, {out_path.stat().st_size // 1024} KB)")


def main():
    # Alternating left/right page placement: every window tilts AWAY from the viewer toward its text column
    jobs = [
        ("agent", "CLI + MCP", ASSETS / "agent-window-auth.jpg", ASSETS / "agent-window-tilted.jpg", "right", "cover"),
        ("workshop", "Rust IDE", ASSETS / "workshop-window-enriched.jpg", ASSETS / "workshop-window-tilted.jpg", "left", "cover"),
        ("assistant", "Thread-first", ASSETS / "assistant-window-enriched.jpg", ASSETS / "assistant-window-tilted.jpg", "right", "cover"),
        ("nexus", "Team server", ASSETS / "nexus-window-workspace.jpg", ASSETS / "nexus-window-tilted.jpg", "left", "cover"),
    ]
    for args in jobs:
        build_tilted_window(*args)
    build_tilted_ipad(ASSETS / "teachpad-window-winter.jpg", ASSETS / "teachpad-ipad-tilted.jpg", tilt="right")


if __name__ == "__main__":
    main()
