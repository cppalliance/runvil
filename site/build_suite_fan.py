"""Composite the five Runvil apps into a fanned poker-hand hero image (suite-fan.png)."""
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ASSETS = Path(__file__).resolve().parent / "landing" / "assets"
OUT = ASSETS / "suite-hero-stack.jpg"

# Media-kit palette
VOID = (14, 15, 18)
DOT = (29, 31, 38)
AMBER_GLOW = (196, 132, 58)
AMBER = (235, 176, 98)
WIN_BG = (23, 24, 27)
CARD_BG = (30, 32, 37)
EDGE = (72, 76, 86)
HAIRLINE = (53, 55, 63)
INK = (245, 236, 221)
MUTED = (159, 164, 176)
GREEN = (87, 223, 82)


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


def make_assistant_placeholder(w: int, h: int) -> Image.Image:
    im = Image.new("RGBA", (w, h), WIN_BG + (255,))
    d = ImageDraw.Draw(im)
    # Left rail
    d.line([(200, 0), (200, h)], fill=HAIRLINE + (255,), width=2)
    for idx, y in enumerate([44, 98, 152, 206]):
        if idx == 0:
            d.rounded_rectangle([20, y, 180, y + 40], radius=8, fill=(44, 42, 38, 255), outline=AMBER + (180,), width=1)
            d.rounded_rectangle([34, y + 14, 150, y + 26], radius=4, fill=INK + (200,))
        else:
            d.rounded_rectangle([34, y + 14, 134 + (idx % 2) * 28, y + 26], radius=4, fill=(92, 96, 108, 255))
    # Main thread placeholder
    d.rounded_rectangle([238, 52, 302, 116], radius=14, fill=(76, 80, 92, 255), outline=(120, 124, 136, 255), width=2)
    d.rounded_rectangle([322, 64, 620, 82], radius=5, fill=(140, 144, 154, 255))
    d.rounded_rectangle([322, 94, 520, 108], radius=4, fill=(84, 88, 98, 255))
    d.rounded_rectangle([238, 156, w - 42, 224], radius=10, fill=(56, 42, 26, 255), outline=AMBER + (150,), width=1)
    d.text((262, 178), "Screenshot placeholder  ·  swap in live Assistant capture", fill=AMBER + (245,), font=font(20, True))
    d.rounded_rectangle([238, 266, w - 120, 284], radius=4, fill=(74, 78, 88, 255))
    d.rounded_rectangle([238, 300, w - 210, 318], radius=4, fill=(74, 78, 88, 255))
    d.rounded_rectangle([238, h - 92, 412, h - 38], radius=10, fill=AMBER + (255,))
    d.text((284, h - 77), "Send turn", fill=(20, 18, 14, 255), font=font(18, True))
    return im


def make_card(title_slug: str, badge_label: str, image_path: Path | None, cw: int, ch: int, featured: bool = False, fit: str = "cover", inner_bg=(14, 17, 23)) -> Image.Image:
    hdr_h = 44
    rad = 18
    card = Image.new("RGBA", (cw, ch), (0, 0, 0, 0))
    mask = Image.new("L", (cw, ch), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, cw - 1, ch - 1], radius=rad, fill=255)

    body = Image.new("RGBA", (cw, ch), WIN_BG + (255,))
    d = ImageDraw.Draw(body)
    d.rectangle([0, 0, cw, hdr_h], fill=(19, 20, 24, 255))
    d.line([(0, hdr_h), (cw, hdr_h)], fill=HAIRLINE + (255,), width=2)
    d.ellipse([18, 16, 30, 28], fill=GREEN + (255,))
    f_m = font(17, mono=True)
    d.text((42, 12), "runvil / ", fill=INK + (255,), font=f_m)
    rw = d.textlength("runvil / ", font=f_m)
    d.text((42 + rw, 12), title_slug, fill=AMBER + (255,), font=f_m)
    f_b = font(13, True)
    bw = d.textlength(badge_label, font=f_b) + 18
    bx = cw - bw - 14
    d.rounded_rectangle([bx, 10, bx + bw, 34], radius=12, fill=(32, 34, 40, 255), outline=(AMBER if featured else HAIRLINE) + (200,), width=1)
    d.text((bx + 9, 14), badge_label, fill=(AMBER if featured else MUTED) + (255,), font=f_b)

    iw, ih = cw, ch - hdr_h
    if image_path is not None and image_path.exists():
        with Image.open(image_path) as src:
            src = src.convert("RGBA")
            if fit == "contain":
                tile = Image.new("RGBA", (iw, ih), inner_bg + (255,))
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
    else:
        ph = make_assistant_placeholder(iw, ih)
        body.paste(ph, (0, hdr_h))

    card.paste(body, (0, 0), mask)
    border_col = AMBER + (225,) if featured else EDGE + (225,)
    ImageDraw.Draw(card).rounded_rectangle([1, 1, cw - 2, ch - 2], radius=rad, outline=border_col, width=3 if featured else 2)
    return card


def place_rotated(canvas: Image.Image, card: Image.Image, cx: int, cy: int, angle: float, shadow_alpha: int = 195):
    rot = card.rotate(angle, resample=Image.Resampling.BICUBIC, expand=True)
    # Soft drop shadow using rotated alpha channel
    alpha = rot.split()[3]
    sh = Image.new("RGBA", (rot.width + 80, rot.height + 80), (0, 0, 0, 0))
    sh_fill = Image.new("RGBA", rot.size, (0, 0, 0, shadow_alpha))
    sh.paste(sh_fill, (40, 56), alpha)
    sh = sh.filter(ImageFilter.GaussianBlur(24))
    sx = cx - sh.width // 2
    sy = cy - sh.height // 2
    canvas.alpha_composite(sh, (sx, sy))
    canvas.alpha_composite(rot, (cx - rot.width // 2, cy - rot.height // 2))


def main():
    W, H = 2400, 1000
    canvas = make_backdrop(W, H)

    # Strictly orthogonal (0°), vertically staggered arch filling the hero rectangle edge to edge:
    # Draw back-to-front: 1st & 5th (lowest) -> 2nd & 4th (raised) -> 3rd TeachPad (center, highest front)
    specs = [
        ("assistant", "Enriched", ASSETS / "assistant-window-enriched.jpg", 620, 620, 0.0, 290, 650, False, "cover"),
        ("agent", "Live capture", ASSETS / "agent-window-auth.jpg", 620, 620, 0.0, 2110, 650, False, "cover"),
        ("workshop", "Enriched", ASSETS / "workshop-window-enriched.jpg", 760, 620, 0.0, 645, 530, False, "cover"),
        ("nexus", "Live capture", ASSETS / "nexus-window-workspace.jpg", 760, 620, 0.0, 1755, 530, False, "cover"),
        ("teachpad", "Live capture", ASSETS / "teachpad-window-winter.jpg", 1040, 690, 0.0, 1200, 415, True, "cover"),
    ]

    for slug, badge, img, cw, ch, angle, cx, cy, feat, fit in specs:
        card = make_card(slug, badge, img, cw, ch, featured=feat, fit=fit)
        place_rotated(canvas, card, cx, cy, angle, shadow_alpha=215 if feat else 170)

    canvas.convert("RGB").save(OUT, optimize=True)
    print("Saved", OUT, canvas.size, f"{OUT.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
