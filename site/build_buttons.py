"""Render button PNGs for Runvil landing page:
- Hero 'Download Suite' button: 2x grander with multi-stop emerald gradient, specular sheen, outer glow, double-ring badge
- 4 individual app nightly download buttons: consistent emerald green with circular down-arrow
- 'Visit Nexus' button: warm amber/yellow (not a download) with circular external-link arrow
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ASSETS = Path(__file__).resolve().parent / "landing" / "assets"

GREEN_TOP = (58, 178, 108)
GREEN_BOT = (32, 128, 72)
GREEN_BORDER = (118, 224, 158)

AMBER_TOP = (244, 192, 112)
AMBER_BOT = (196, 132, 54)
AMBER_BORDER = (255, 224, 168)

INK_LIGHT = (246, 252, 248)
SUB_LIGHT = (210, 242, 222)
INK_DARK = (26, 20, 12)
SUB_DARK = (56, 40, 20)


def font(size: int, bold: bool = True):
    cands = [
        r"C:\Windows\Fonts\segoeuib.ttf" if bold else r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arialbd.ttf" if bold else r"C:\Windows\Fonts\arial.ttf",
    ]
    for p in cands:
        if Path(p).exists():
            return ImageFont.truetype(p, size)
    return ImageFont.load_default()


def vertical_gradient(w: int, h: int, top: tuple, bot: tuple) -> Image.Image:
    im = Image.new("RGBA", (w, h))
    px = im.load()
    for y in range(h):
        t = y / max(1, h - 1)
        r = int(top[0] * (1 - t) + bot[0] * t)
        g = int(top[1] * (1 - t) + bot[1] * t)
        b = int(top[2] * (1 - t) + bot[2] * t)
        for x in range(w):
            px[x, y] = (r, g, b, 255)
    return im


def make_button(
    filename: str,
    line1: str,
    line2: str,
    *,
    w: int = 340,
    h: int = 92,
    top=GREEN_TOP,
    bot=GREEN_BOT,
    border=GREEN_BORDER,
    ink=INK_LIGHT,
    sub=SUB_LIGHT,
    shadow_col=(14, 72, 38, 130),
    icon: str = "down",
) -> None:
    S = 2
    W, H = w * S, h * S
    pad = 8 * S
    bw, bh = W - 2 * pad, H - 2 * pad
    rad = 22 * S

    canvas = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    sh = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(sh).rounded_rectangle(
        [pad, pad + 4 * S, pad + bw, pad + bh + 6 * S], radius=rad, fill=shadow_col
    )
    canvas.alpha_composite(sh.filter(ImageFilter.GaussianBlur(8 * S)))

    grad = vertical_gradient(bw, bh, top, bot)
    mask = Image.new("L", (bw, bh), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, bw - 1, bh - 1], radius=rad, fill=255)
    canvas.paste(grad, (pad, pad), mask)

    # Crisp border + icon badge on RGBA overlay for true alpha compositing
    ov = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    od = ImageDraw.Draw(ov)
    od.rounded_rectangle(
        [pad + 1, pad + 1, pad + bw - 2, pad + bh - 2],
        radius=rad,
        outline=border + (205,),
        width=2 * S,
    )

    r_circ = 24 * S
    cx = pad + 44 * S
    cy = pad + bh // 2
    fill_circ = (255, 255, 255, 50) if icon == "down" else (26, 20, 12, 32)
    ring_col = (255, 255, 255, 240) if icon == "down" else (26, 20, 12, 220)
    od.ellipse([cx - r_circ, cy - r_circ, cx + r_circ, cy + r_circ], fill=fill_circ, outline=ring_col, width=3 * S)

    aw = 4 * S
    if icon == "down":
        od.line([(cx, cy - 11 * S), (cx, cy + 9 * S)], fill=ink + (255,), width=aw)
        od.line([(cx - 9 * S, cy + 1 * S), (cx, cy + 10 * S)], fill=ink + (255,), width=aw)
        od.line([(cx + 9 * S, cy + 1 * S), (cx, cy + 10 * S)], fill=ink + (255,), width=aw)
    else:
        # External up-right arrow for "Visit Nexus"
        od.line([(cx - 9 * S, cy + 9 * S), (cx + 9 * S, cy - 9 * S)], fill=ink + (255,), width=aw)
        od.line([(cx - 1 * S, cy - 9 * S), (cx + 9 * S, cy - 9 * S)], fill=ink + (255,), width=aw)
        od.line([(cx + 9 * S, cy - 9 * S), (cx + 9 * S, cy + 1 * S)], fill=ink + (255,), width=aw)

    tx = cx + r_circ + 20 * S
    od.text((tx, cy - 23 * S), line1, fill=ink + (255,), font=font(21 * S, bold=True))
    od.text((tx, cy + 6 * S), line2, fill=sub + (245,), font=font(14 * S, bold=False))
    canvas.alpha_composite(ov)

    out = ASSETS / filename
    bg = Image.new("RGBA", (w, h), (14, 15, 18, 255))
    bg.alpha_composite(canvas.resize((w, h), Image.Resampling.LANCZOS))
    bg.convert("RGB").save(out, format="JPEG", quality=84, optimize=True, progressive=True)
    print(f"Saved {out.name:28s} {w}x{h}")


def make_grand_suite_button(filename: str, w: int = 620, h: int = 184) -> None:
    """Twice as large and grand hero button with outer glow, double rim, top sheen, and double-ring badge."""
    S = 2
    W, H = w * S, h * S
    pad = 22 * S
    bw, bh = W - 2 * pad, H - 2 * pad
    rad = 34 * S

    canvas = Image.new("RGBA", (W, H), (0, 0, 0, 0))

    # 1. Outer ambient emerald bloom
    glow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(glow).rounded_rectangle(
        [pad - 6 * S, pad + 6 * S, pad + bw + 6 * S, pad + bh + 12 * S],
        radius=rad + 6 * S,
        fill=(48, 206, 122, 135),
    )
    canvas.alpha_composite(glow.filter(ImageFilter.GaussianBlur(22 * S)))

    # 2. Rich diagonal-ish multi-stop emerald gradient body
    grad = Image.new("RGBA", (bw, bh))
    px = grad.load()
    for y in range(bh):
        ty = y / max(1, bh - 1)
        for x in range(bw):
            tx = x / max(1, bw - 1)
            t = 0.65 * ty + 0.35 * (1.0 - tx)
            r = int(84 * (1 - t) + 20 * t)
            g = int(214 * (1 - t) + 114 * t)
            b = int(134 * (1 - t) + 64 * t)
            px[x, y] = (r, g, b, 255)

    mask = Image.new("L", (bw, bh), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, bw - 1, bh - 1], radius=rad, fill=255)
    canvas.paste(grad, (pad, pad), mask)

    # 3. Glossy upper specular sheen (clipped inside button rounded rect)
    sheen_layer = Image.new("RGBA", (bw, bh), (0, 0, 0, 0))
    sd = ImageDraw.Draw(sheen_layer)
    sd.ellipse([-bw * 0.12, -bh * 0.72, bw * 1.12, bh * 0.56], fill=(255, 255, 255, 62))
    sheen_clipped = Image.new("RGBA", (bw, bh), (0, 0, 0, 0))
    sheen_clipped.paste(sheen_layer, (0, 0), mask)
    canvas.alpha_composite(sheen_clipped, (pad, pad))

    # 4. Double bezel rim + subtle inner highlight line
    ov = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    od = ImageDraw.Draw(ov)
    od.rounded_rectangle(
        [pad, pad, pad + bw, pad + bh],
        radius=rad,
        outline=(168, 250, 200, 235),
        width=4 * S,
    )
    od.rounded_rectangle(
        [pad + 7 * S, pad + 7 * S, pad + bw - 7 * S, pad + bh - 7 * S],
        radius=rad - 7 * S,
        outline=(255, 255, 255, 80),
        width=2 * S,
    )

    # 5. Double-ring circular down-arrow emblem with soft inner glow
    r_outer = 42 * S
    r_inner = 34 * S
    cx = pad + 74 * S
    cy = pad + bh // 2
    od.ellipse(
        [cx - r_outer, cy - r_outer, cx + r_outer, cy + r_outer],
        fill=(255, 255, 255, 34),
        outline=(220, 255, 232, 235),
        width=3 * S,
    )
    od.ellipse(
        [cx - r_inner, cy - r_inner, cx + r_inner, cy + r_inner],
        fill=(255, 255, 255, 42),
        outline=(255, 255, 255, 165),
        width=2 * S,
    )
    # Bold down arrow
    aw = 6 * S
    od.line([(cx, cy - 18 * S), (cx, cy + 15 * S)], fill=INK_LIGHT + (255,), width=aw)
    od.line([(cx - 14 * S, cy + 3 * S), (cx, cy + 17 * S)], fill=INK_LIGHT + (255,), width=aw)
    od.line([(cx + 14 * S, cy + 3 * S), (cx, cy + 17 * S)], fill=INK_LIGHT + (255,), width=aw)

    # 6. Bold grand typography + crisp sparkle accent dot on far right
    tx = cx + r_outer + 30 * S
    od.text((tx, cy - 36 * S), "Download Suite", fill=INK_LIGHT + (255,), font=font(38 * S, bold=True))
    od.text((tx, cy + 14 * S), "Runvil installer  ·  Latest release", fill=(224, 248, 234, 245), font=font(20 * S, bold=False))

    # Subtle 4-point gleam in top-right corner inside the rim
    gx, gy = pad + bw - 38 * S, pad + 32 * S
    od.polygon([(gx, gy - 10 * S), (gx + 3 * S, gy - 3 * S), (gx + 10 * S, gy), (gx + 3 * S, gy + 3 * S),
                (gx, gy + 10 * S), (gx - 3 * S, gy + 3 * S), (gx - 10 * S, gy), (gx - 3 * S, gy - 3 * S)],
               fill=(255, 255, 255, 195))

    canvas.alpha_composite(ov)
    out = ASSETS / filename
    bg = Image.new("RGBA", (w, h), (14, 15, 18, 255))
    bg.alpha_composite(canvas.resize((w, h), Image.Resampling.LANCZOS))
    bg.convert("RGB").save(out, format="JPEG", quality=84, optimize=True, progressive=True)
    print(f"Saved {out.name:28s} {w}x{h} (GRAND HERO)")


def main():
    ASSETS.mkdir(parents=True, exist_ok=True)
    make_grand_suite_button("suite-download-button.jpg", w=620, h=184)
    make_button("suite-mobile-button.jpg", "Download Suite", "Latest installer", w=340, h=96)
    make_button("teachpad-download-button.jpg", "Download TeachPad", "Nightly build")
    make_button("agent-download-button.jpg", "Download Agent", "Nightly build")
    make_button("workshop-download-button.jpg", "Download Workshop", "Nightly build")
    make_button("assistant-download-button.jpg", "Download Assistant", "Nightly build")
    make_button(
        "nexus-visit-button.jpg",
        "Visit Nexus",
        "Open web workspace",
        top=AMBER_TOP,
        bot=AMBER_BOT,
        border=AMBER_BORDER,
        ink=INK_DARK,
        sub=SUB_DARK,
        shadow_col=(140, 88, 24, 130),
        icon="external",
    )


if __name__ == "__main__":
    main()
