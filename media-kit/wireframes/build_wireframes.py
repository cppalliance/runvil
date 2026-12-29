"""Build text-free, avatar-free, dark color-coded layout wireframes for Runvil artwork."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter
import numpy as np

OUT = Path(__file__).resolve().parent.parent / ".preview"
OUT.mkdir(parents=True, exist_ok=True)

# Dark-mode visual language values (no white-on-black blowout!)
VOID = (14, 15, 18)
DOT = (29, 31, 38)
WIN_BG = (23, 24, 27)
WIN_DIM = (18, 19, 22)
WIN_EDGE = (68, 72, 82)
CARD_BG = (38, 38, 41)
CARD_EDGE = (102, 106, 118)
HAIRLINE = (53, 55, 63)
CODE_BG = (17, 18, 22)
DEVICE_BODY = (30, 32, 37)
DEVICE_BEZEL = (12, 13, 15)
DEVICE_EDGE = (92, 96, 108)
AMBER = (235, 176, 98)
AMBER_TINT = (74, 52, 29)
AMBER_GLOW = (196, 132, 58)
AVATAR_SLOT = (88, 92, 104)
AVATAR_EDGE = (132, 136, 150)
GREEN = (87, 223, 82)
BAR_STRONG = (142, 146, 156)
BAR_SOFT = (74, 78, 88)


def find_coeffs(pa, pb):
    """Perspective coefficients mapping destination quad pb to source quad pa."""
    matrix = []
    for p1, p2 in zip(pa, pb):
        matrix.append([p1[0], p1[1], 1, 0, 0, 0, -p2[0] * p1[0], -p2[0] * p1[1]])
        matrix.append([0, 0, 0, p1[0], p1[1], 1, -p2[1] * p1[0], -p2[1] * p1[1]])
    A = np.matrix(matrix, dtype=float)
    B = np.array(pb).reshape(8)
    res = np.dot(np.linalg.inv(A.T * A) * A.T, B)
    return np.array(res).reshape(8)


def draw_rrect(draw, box, r, fill=None, outline=None, width=1):
    draw.rounded_rectangle(box, radius=r, fill=fill, outline=outline, width=width)


def make_backdrop(w, h, glow_box=None, glow_alpha=72):
    """Dark dot-grid backdrop with a broad diagonal linear amber wash from bottom-right across ~2/3 of the frame."""
    # Normalized diagonal coordinate from top-left (0) to bottom-right (1)
    xs = np.linspace(0.0, 1.0, w, dtype=np.float32)[None, :]
    ys = np.linspace(0.0, 1.0, h, dtype=np.float32)[:, None]
    # Linear ramp anchored at bottom-right, reaching zero by ~1/3 from top-left (covers ~2/3 of canvas)
    diag = np.clip((0.55 * xs + 0.45 * ys - 0.34) / 0.66, 0.0, 1.0)
    strength = (diag ** 1.15) * (glow_alpha / 255.0) * 0.92
    bg = np.empty((h, w, 4), dtype=np.uint8)
    for c in range(3):
        bg[:, :, c] = np.clip(VOID[c] * (1.0 - strength) + AMBER_GLOW[c] * strength, 0, 255).astype(np.uint8)
    bg[:, :, 3] = 255
    canvas = Image.fromarray(bg, mode="RGBA")
    dd = ImageDraw.Draw(canvas)
    for y in range(18, h, 32):
        for x in range(18, w, 32):
            dd.ellipse([x - 1, y - 1, x + 1, y + 1], fill=DOT + (255,))
    return canvas


def draw_window_chrome(d, uw, uh, S, include_review_and_os=True, dimmed=False):
    bg = WIN_DIM if dimmed else WIN_BG
    edge = HAIRLINE if dimmed else WIN_EDGE
    bar_s = (68, 71, 79) if dimmed else BAR_STRONG
    bar_m = (46, 48, 55) if dimmed else BAR_SOFT
    amb = (128, 96, 56) if dimmed else AMBER
    grn = (54, 118, 52) if dimmed else GREEN
    av = (58, 61, 69) if dimmed else AVATAR_SLOT
    av_e = (80, 84, 94) if dimmed else AVATAR_EDGE

    draw_rrect(d, [4, 4, uw - 4, uh - 4], 24 * S, fill=bg + (255,), outline=edge + (255,), width=2 * S)
    hdr_h = 74 * S
    d.line([(4, hdr_h), (uw - 4, hdr_h)], fill=HAIRLINE + (255,), width=2 * S)
    d.ellipse([28 * S, 27 * S, 46 * S, 45 * S], fill=grn + (255,))
    draw_rrect(d, [64 * S, 29 * S, 174 * S, 43 * S], 5 * S, fill=bar_s + (255,))
    draw_rrect(d, [186 * S, 29 * S, 266 * S, 43 * S], 5 * S, fill=amb + (255,))

    if include_review_and_os:
        draw_rrect(d, [uw - 370 * S, 20 * S, uw - 280 * S, 54 * S], 17 * S, outline=HAIRLINE + (255,), width=2 * S)
        draw_rrect(d, [uw - 262 * S, 18 * S, uw - 224 * S, 56 * S], 8 * S, fill=av + (255,), outline=av_e + (255,), width=2 * S)
        draw_rrect(d, [uw - 212 * S, 18 * S, uw - 174 * S, 56 * S], 8 * S, fill=av + (255,), outline=av_e + (255,), width=2 * S)
        d.line([(uw - 140 * S, 37 * S), (uw - 122 * S, 37 * S)], fill=bar_m + (255,), width=2 * S)
        d.rectangle([uw - 100 * S, 29 * S, uw - 84 * S, 45 * S], outline=bar_m + (255,), width=2 * S)
        d.line([(uw - 62 * S, 29 * S), (uw - 46 * S, 45 * S)], fill=bar_m + (255,), width=2 * S)
        d.line([(uw - 46 * S, 29 * S), (uw - 62 * S, 45 * S)], fill=bar_m + (255,), width=2 * S)
    else:
        draw_rrect(d, [uw - 120 * S, 18 * S, uw - 82 * S, 56 * S], 8 * S, fill=av + (255,), outline=av_e + (255,), width=2 * S)
        draw_rrect(d, [uw - 70 * S, 18 * S, uw - 32 * S, 56 * S], 8 * S, fill=av + (255,), outline=av_e + (255,), width=2 * S)
    return hdr_h


def draw_left_rail(d, hdr_h, uh, S, active_idx=1):
    rail_w = 88 * S
    d.line([(rail_w, hdr_h), (rail_w, uh - 4)], fill=HAIRLINE + (255,), width=2 * S)
    for idx, iy in enumerate([132, 224, 316, 408, 500]):
        if idx == active_idx:
            d.rounded_rectangle([6 * S, (iy - 26) * S, 12 * S, (iy + 26) * S], radius=3 * S, fill=AMBER + (255,))
            draw_rrect(d, [22 * S, (iy - 22) * S, 66 * S, (iy + 22) * S], 10 * S, fill=AMBER_TINT + (150,), outline=AMBER + (255,), width=2 * S)
            draw_rrect(d, [32 * S, (iy - 10) * S, 56 * S, (iy + 10) * S], 4 * S, outline=AMBER + (255,), width=2 * S)
        else:
            draw_rrect(d, [30 * S, (iy - 12) * S, 58 * S, (iy + 12) * S], 6 * S, outline=BAR_SOFT + (255,), width=2 * S)
    return rail_w


def build_01_research_in_context():
    W, H, S = 1920, 1080, 2
    uw, uh = 1480 * S, 840 * S
    flat = Image.new("RGBA", (uw, uh), (0, 0, 0, 0))
    d = ImageDraw.Draw(flat)
    hdr_h = draw_window_chrome(d, uw, uh, S, include_review_and_os=True)
    draw_left_rail(d, hdr_h, uh, S, active_idx=1)

    mx = 148 * S
    draw_rrect(d, [mx, 132 * S, mx + 240 * S, 146 * S], 4 * S, fill=BAR_SOFT + (255,))
    draw_rrect(d, [mx, 174 * S, mx + 690 * S, 224 * S], 8 * S, fill=BAR_STRONG + (255,))
    draw_rrect(d, [mx, 256 * S, mx + 64 * S, 320 * S], 13 * S, fill=AVATAR_SLOT + (255,), outline=AVATAR_EDGE + (255,), width=2 * S)
    draw_rrect(d, [mx + 84 * S, 276 * S, mx + 210 * S, 298 * S], 5 * S, fill=BAR_STRONG + (255,))
    d.line([(mx, 362 * S), (920 * S, 362 * S)], fill=HAIRLINE + (255,), width=2 * S)
    draw_rrect(d, [mx, 404 * S, mx + 290 * S, 434 * S], 6 * S, fill=BAR_STRONG + (255,))
    draw_rrect(d, [mx, 452 * S, mx + 460 * S, 468 * S], 5 * S, fill=BAR_SOFT + (255,))

    cb = [mx, 506 * S, 896 * S, 744 * S]
    draw_rrect(d, cb, 16 * S, fill=CODE_BG + (255,), outline=HAIRLINE + (255,), width=2 * S)
    draw_rrect(d, [mx + 30 * S, 540 * S, mx + 400 * S, 560 * S], 4 * S, fill=BAR_SOFT + (255,))
    draw_rrect(d, [mx + 74 * S, 584 * S, mx + 360 * S, 604 * S], 4 * S, fill=BAR_SOFT + (255,))
    draw_rrect(d, [mx + 14 * S, 622 * S, 868 * S, 668 * S], 8 * S, fill=AMBER_TINT + (220,), outline=AMBER_GLOW + (150,), width=1 * S)
    draw_rrect(d, [mx + 74 * S, 636 * S, mx + 628 * S, 654 * S], 4 * S, fill=BAR_STRONG + (255,))
    dot_cx, dot_cy = 842 * S, 645 * S
    draw_rrect(d, [mx + 30 * S, 690 * S, mx + 52 * S, 710 * S], 4 * S, fill=BAR_SOFT + (255,))

    cx1, cy1, cx2, cy2 = 974 * S, 200 * S, 1528 * S, 738 * S
    ow = max(uw, cx2 + 40 * S)
    full = Image.new("RGBA", (ow, uh), (0, 0, 0, 0))
    full.alpha_composite(flat, (0, 0))

    shadow = Image.new("RGBA", (ow, uh), (0, 0, 0, 0))
    draw_rrect(ImageDraw.Draw(shadow), [cx1 - 12 * S, cy1 + 18 * S, cx2 + 12 * S, cy2 + 28 * S], 22 * S, fill=(0, 0, 0, 185))
    full.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(22 * S)))

    ld = ImageDraw.Draw(full)
    ld.line([(dot_cx, dot_cy), (904 * S, dot_cy), (938 * S, 556 * S), (cx1, 556 * S)], fill=AMBER + (255,), width=4 * S, joint="curve")
    ld.ellipse([dot_cx - 8 * S, dot_cy - 8 * S, dot_cx + 8 * S, dot_cy + 8 * S], fill=AMBER + (255,))

    draw_rrect(ld, [cx1, cy1, cx2, cy2], 22 * S, fill=CARD_BG + (255,), outline=CARD_EDGE + (255,), width=2 * S)
    pad_c = 38 * S
    draw_rrect(ld, [cx1 + pad_c, cy1 + 36 * S, cx1 + pad_c + 86 * S, cy1 + 122 * S], 17 * S, fill=AVATAR_SLOT + (255,), outline=AVATAR_EDGE + (255,), width=2 * S)
    draw_rrect(ld, [cx1 + pad_c + 108 * S, cy1 + 52 * S, cx1 + pad_c + 260 * S, cy1 + 74 * S], 5 * S, fill=BAR_STRONG + (255,))
    draw_rrect(ld, [cx1 + pad_c + 108 * S, cy1 + 88 * S, cx1 + pad_c + 320 * S, cy1 + 104 * S], 4 * S, fill=BAR_SOFT + (255,))
    ld.line([(cx1 + pad_c, cy1 + 158 * S), (cx2 - pad_c, cy1 + 158 * S)], fill=HAIRLINE + (255,), width=2 * S)
    draw_rrect(ld, [cx1 + pad_c, cy1 + 196 * S, cx1 + pad_c + 52 * S, cy1 + 260 * S], 8 * S, outline=BAR_STRONG + (255,), width=2 * S)
    draw_rrect(ld, [cx1 + pad_c + 74 * S, cy1 + 202 * S, cx2 - pad_c, cy1 + 224 * S], 5 * S, fill=BAR_STRONG + (255,))
    draw_rrect(ld, [cx1 + pad_c + 74 * S, cy1 + 238 * S, cx1 + pad_c + 290 * S, cy1 + 252 * S], 4 * S, fill=BAR_SOFT + (255,))
    ld.line([(cx1 + pad_c, cy1 + 296 * S), (cx2 - pad_c, cy1 + 296 * S)], fill=HAIRLINE + (255,), width=2 * S)
    draw_rrect(ld, [cx1 + pad_c, cy1 + 332 * S, cx2 - pad_c - 18 * S, cy1 + 350 * S], 4 * S, fill=BAR_STRONG + (255,))
    draw_rrect(ld, [cx1 + pad_c, cy1 + 368 * S, cx2 - pad_c - 70 * S, cy1 + 386 * S], 4 * S, fill=BAR_STRONG + (255,))
    draw_rrect(ld, [cx1 + pad_c, cy2 - 104 * S, cx1 + pad_c + 276 * S, cy2 - 36 * S], 14 * S, fill=AMBER + (255,))
    draw_rrect(ld, [cx1 + pad_c + 318 * S, cy2 - 78 * S, cx1 + pad_c + 402 * S, cy2 - 60 * S], 4 * S, fill=BAR_STRONG + (255,))

    canvas = make_backdrop(W, H, (1180, 460, 2120, 1280))
    src_quad = [(0, 0), (ow, 0), (ow, uh), (0, uh)]
    dst_quad = [(186, 86), (1740, 152), (1740, 916), (186, 976)]
    warped = full.transform((W, H), Image.Transform.PERSPECTIVE, find_coeffs(dst_quad, src_quad), Image.Resampling.BICUBIC)
    canvas.alpha_composite(warped)
    canvas.convert("RGB").save(OUT / "01-research-in-context.png")


def build_02_desktop_window():
    """Standalone flat desktop application window - NO overlay card."""
    W, H, S = 1920, 1080, 2
    uw, uh = 1520 * S, 840 * S
    flat = Image.new("RGBA", (uw, uh), (0, 0, 0, 0))
    d = ImageDraw.Draw(flat)
    hdr_h = draw_window_chrome(d, uw, uh, S, include_review_and_os=False)
    draw_left_rail(d, hdr_h, uh, S, active_idx=0)

    mx = 152 * S
    # Kicker + headline + author row
    draw_rrect(d, [mx, 130 * S, mx + 240 * S, 144 * S], 4 * S, fill=BAR_SOFT + (255,))
    draw_rrect(d, [mx, 170 * S, mx + 760 * S, 224 * S], 8 * S, fill=BAR_STRONG + (255,))
    draw_rrect(d, [mx, 256 * S, mx + 60 * S, 316 * S], 12 * S, fill=AVATAR_SLOT + (255,), outline=AVATAR_EDGE + (255,), width=2 * S)
    draw_rrect(d, [mx + 78 * S, 276 * S, mx + 220 * S, 296 * S], 5 * S, fill=BAR_STRONG + (255,))
    draw_rrect(d, [mx + 242 * S, 278 * S, mx + 360 * S, 294 * S], 4 * S, fill=BAR_SOFT + (255,))
    d.line([(mx, 356 * S), (uw - 76 * S, 356 * S)], fill=HAIRLINE + (255,), width=2 * S)

    # Single clean focal content block (no overlapping card)
    draw_rrect(d, [mx, 400 * S, uw - 76 * S, 676 * S], 18 * S, fill=CODE_BG + (255,), outline=HAIRLINE + (255,), width=2 * S)
    for i, y in enumerate([442, 492, 542, 592]):
        if i == 2:
            draw_rrect(d, [mx + 20 * S, (y - 14) * S, uw - 96 * S, (y + 30) * S], 8 * S, fill=AMBER_TINT + (210,), outline=AMBER_GLOW + (140,), width=1 * S)
            draw_rrect(d, [mx + 44 * S, y * S, mx + 780 * S, (y + 18) * S], 4 * S, fill=BAR_STRONG + (255,))
        else:
            wbar = [620, 480, 780, 340][i]
            draw_rrect(d, [mx + 44 * S, y * S, mx + (44 + wbar) * S, (y + 18) * S], 4 * S, fill=BAR_SOFT + (255,))

    # Bottom action bar inside the window (primary amber button + secondary text)
    draw_rrect(d, [mx, 722 * S, mx + 260 * S, 786 * S], 14 * S, fill=AMBER + (255,))
    draw_rrect(d, [mx + 298 * S, 745 * S, mx + 412 * S, 763 * S], 4 * S, fill=BAR_STRONG + (255,))

    canvas = make_backdrop(W, H, (1240, 480, 2120, 1240), glow_alpha=64)
    src_quad = [(0, 0), (uw, 0), (uw, uh), (0, uh)]
    dst_quad = [(194, 92), (1736, 150), (1736, 922), (194, 978)]
    warped = full = flat.transform((W, H), Image.Transform.PERSPECTIVE, find_coeffs(dst_quad, src_quad), Image.Resampling.BICUBIC)
    canvas.alpha_composite(warped)
    canvas.convert("RGB").save(OUT / "02-desktop-window.png")


def build_03_modal_dialog():
    """Centered flat modal dialog layered over a dimmed flat desktop window."""
    W, H, S = 1920, 1080, 2
    uw, uh = 1520 * S, 840 * S
    flat = Image.new("RGBA", (uw, uh), (0, 0, 0, 0))
    d = ImageDraw.Draw(flat)
    hdr_h = draw_window_chrome(d, uw, uh, S, include_review_and_os=False, dimmed=True)
    d.line([(88 * S, hdr_h), (88 * S, uh - 4)], fill=HAIRLINE + (160,), width=2 * S)
    # Subtle dimmed content hint behind dialog
    draw_rrect(d, [152 * S, 150 * S, 760 * S, 198 * S], 8 * S, fill=(36, 38, 44, 255))
    draw_rrect(d, [152 * S, 240 * S, 1420 * S, 680 * S], 16 * S, fill=(22, 23, 27, 255), outline=(42, 44, 52, 255), width=2 * S)

    # Flat centered dialog card + soft drop shadow
    dx1, dy1, dx2, dy2 = 360 * S, 148 * S, 1160 * S, 712 * S
    shadow = Image.new("RGBA", (uw, uh), (0, 0, 0, 0))
    draw_rrect(ImageDraw.Draw(shadow), [dx1 - 14 * S, dy1 + 20 * S, dx2 + 14 * S, dy2 + 30 * S], 24 * S, fill=(0, 0, 0, 200))
    flat.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(26 * S)))

    ld = ImageDraw.Draw(flat)
    draw_rrect(ld, [dx1, dy1, dx2, dy2], 22 * S, fill=CARD_BG + (255,), outline=CARD_EDGE + (255,), width=2 * S)
    pad = 48 * S
    # Amber outline icon + headline
    draw_rrect(ld, [dx1 + pad, dy1 + 44 * S, dx1 + pad + 48 * S, dy1 + 92 * S], 10 * S, outline=AMBER + (255,), width=3 * S)
    draw_rrect(ld, [dx1 + pad + 72 * S, dy1 + 52 * S, dx1 + pad + 460 * S, dy1 + 86 * S], 6 * S, fill=BAR_STRONG + (255,))
    ld.line([(dx1 + pad, dy1 + 128 * S), (dx2 - pad, dy1 + 128 * S)], fill=HAIRLINE + (255,), width=2 * S)

    # Two collaborator rows with rounded-rectangle avatars + amber checkboxes
    for row_y in [dy1 + 168 * S, dy1 + 286 * S]:
        draw_rrect(ld, [dx1 + pad, row_y, dx1 + pad + 76 * S, row_y + 76 * S], 15 * S, fill=AVATAR_SLOT + (255,), outline=AVATAR_EDGE + (255,), width=2 * S)
        draw_rrect(ld, [dx1 + pad + 102 * S, row_y + 24 * S, dx1 + pad + 320 * S, row_y + 52 * S], 6 * S, fill=BAR_STRONG + (255,))
        # Amber checked box
        draw_rrect(ld, [dx2 - pad - 48 * S, row_y + 14 * S, dx2 - pad, row_y + 62 * S], 10 * S, fill=AMBER + (255,))
    ld.line([(dx1 + pad, dy1 + 402 * S), (dx2 - pad, dy1 + 402 * S)], fill=HAIRLINE + (255,), width=2 * S)

    # Bottom action row
    draw_rrect(ld, [dx1 + pad, dy2 - 110 * S, dx1 + pad + 150 * S, dy2 - 44 * S], 14 * S, outline=HAIRLINE + (255,), width=2 * S)
    draw_rrect(ld, [dx2 - pad - 290 * S, dy2 - 110 * S, dx2 - pad, dy2 - 44 * S], 14 * S, fill=AMBER + (255,))

    canvas = make_backdrop(W, H, (980, 420, 1980, 1220), glow_alpha=68)
    src_quad = [(0, 0), (uw, 0), (uw, uh), (0, uh)]
    dst_quad = [(194, 92), (1736, 150), (1736, 922), (194, 978)]
    warped = flat.transform((W, H), Image.Transform.PERSPECTIVE, find_coeffs(dst_quad, src_quad), Image.Resampling.BICUBIC)
    canvas.alpha_composite(warped)
    canvas.convert("RGB").save(OUT / "03-modal-dialog.png")


def build_04_three_stage_flow():
    """Horizontal 3-card flow inside one flat window - NO overlay pop-up."""
    W, H, S = 1920, 1080, 2
    uw, uh = 1520 * S, 840 * S
    flat = Image.new("RGBA", (uw, uh), (0, 0, 0, 0))
    d = ImageDraw.Draw(flat)
    draw_window_chrome(d, uw, uh, S, include_review_and_os=False)

    # Headline
    draw_rrect(d, [76 * S, 136 * S, 690 * S, 196 * S], 8 * S, fill=BAR_STRONG + (255,))

    # Three equal flat cards linked left-to-right by amber connectors
    gap = 64 * S
    cw = (uw - 152 * S - 2 * gap) // 3
    cy1, cy2 = 278 * S, 626 * S
    for i in range(3):
        cx1 = 76 * S + i * (cw + gap)
        cx2 = cx1 + cw
        is_last = i == 2
        border = AMBER if is_last else CARD_EDGE
        fill = (42, 39, 36) if is_last else CARD_BG
        draw_rrect(d, [cx1, cy1, cx2, cy2], 20 * S, fill=fill + (255,), outline=border + (255,), width=(3 if is_last else 2) * S)
        # Icon chip placeholder (rounded square)
        chip_col = AMBER_TINT if is_last else (50, 54, 64)
        chip_edge = AMBER if is_last else BAR_SOFT
        draw_rrect(d, [cx1 + 36 * S, cy1 + 40 * S, cx1 + 114 * S, cy1 + 118 * S], 16 * S, fill=chip_col + (255,), outline=chip_edge + (255,), width=2 * S)
        # Card title bar
        draw_rrect(d, [cx1 + 36 * S, cy1 + 158 * S, cx2 - 54 * S, cy1 + 190 * S], 6 * S, fill=BAR_STRONG + (255,))
        # Rounded-rectangle avatar + author name bar
        draw_rrect(d, [cx1 + 36 * S, cy2 - 102 * S, cx1 + 98 * S, cy2 - 40 * S], 13 * S, fill=AVATAR_SLOT + (255,), outline=AVATAR_EDGE + (255,), width=2 * S)
        draw_rrect(d, [cx1 + 118 * S, cy2 - 80 * S, cx1 + 264 * S, cy2 - 62 * S], 5 * S, fill=BAR_SOFT + (255,))
        if i < 2:
            # Amber connector arrow
            ay = (cy1 + cy2) // 2
            d.line([(cx2 + 8 * S, ay), (cx2 + gap - 10 * S, ay)], fill=AMBER + (255,), width=4 * S)
            d.polygon([(cx2 + gap - 22 * S, ay - 9 * S), (cx2 + gap - 6 * S, ay), (cx2 + gap - 22 * S, ay + 9 * S)], fill=AMBER + (255,))

    # Bottom-right primary amber CTA
    draw_rrect(d, [uw - 356 * S, 704 * S, uw - 76 * S, 774 * S], 14 * S, fill=AMBER + (255,))

    canvas = make_backdrop(W, H, (1240, 440, 2120, 1260), glow_alpha=72)
    src_quad = [(0, 0), (uw, 0), (uw, uh), (0, uh)]
    dst_quad = [(194, 92), (1736, 150), (1736, 922), (194, 978)]
    warped = flat.transform((W, H), Image.Transform.PERSPECTIVE, find_coeffs(dst_quad, src_quad), Image.Resampling.BICUBIC)
    canvas.alpha_composite(warped)
    canvas.convert("RGB").save(OUT / "04-three-stage-flow.png")


def build_05_phone_app():
    """Real smartphone hardware frame (vertical) running the flat dark Runvil UI."""
    W, H, S = 1080, 1920, 2
    pw, ph = 560 * S, 1140 * S
    phone = Image.new("RGBA", (pw, ph), (0, 0, 0, 0))
    d = ImageDraw.Draw(phone)

    # Outer real metal phone body + bezel
    draw_rrect(d, [6, 6, pw - 6, ph - 6], 82 * S, fill=DEVICE_BODY + (255,), outline=DEVICE_EDGE + (255,), width=4 * S)
    draw_rrect(d, [22 * S, 22 * S, pw - 22 * S, ph - 22 * S], 68 * S, fill=DEVICE_BEZEL + (255,))
    # Inner OLED screen
    sx1, sy1, sx2, sy2 = 34 * S, 34 * S, pw - 34 * S, ph - 34 * S
    draw_rrect(d, [sx1, sy1, sx2, sy2], 56 * S, fill=WIN_BG + (255,))
    # Dynamic Island cutout
    draw_rrect(d, [(pw - 134 * S) // 2, sy1 + 18 * S, (pw + 134 * S) // 2, sy1 + 52 * S], 17 * S, fill=(6, 6, 8, 255))

    # Top app bar inside screen
    ty = sy1 + 88 * S
    d.ellipse([sx1 + 32 * S, ty + 6 * S, sx1 + 48 * S, ty + 22 * S], fill=GREEN + (255,))
    draw_rrect(d, [sx1 + 64 * S, ty + 7 * S, sx1 + 168 * S, ty + 21 * S], 4 * S, fill=BAR_STRONG + (255,))
    draw_rrect(d, [sx1 + 180 * S, ty + 7 * S, sx1 + 252 * S, ty + 21 * S], 4 * S, fill=AMBER + (255,))
    draw_rrect(d, [sx2 - 74 * S, ty - 6 * S, sx2 - 30 * S, ty + 38 * S], 9 * S, fill=AVATAR_SLOT + (255,), outline=AVATAR_EDGE + (255,), width=2 * S)
    d.line([(sx1 + 24 * S, ty + 58 * S), (sx2 - 24 * S, ty + 58 * S)], fill=HAIRLINE + (255,), width=2 * S)

    # Headline
    draw_rrect(d, [sx1 + 32 * S, ty + 96 * S, sx2 - 80 * S, ty + 140 * S], 7 * S, fill=BAR_STRONG + (255,))
    # Primary raised card
    cy1, cy2 = ty + 178 * S, ty + 540 * S
    draw_rrect(d, [sx1 + 28 * S, cy1, sx2 - 28 * S, cy2], 24 * S, fill=CARD_BG + (255,), outline=CARD_EDGE + (255,), width=2 * S)
    draw_rrect(d, [sx1 + 58 * S, cy1 + 36 * S, sx1 + 126 * S, cy1 + 104 * S], 14 * S, fill=AVATAR_SLOT + (255,), outline=AVATAR_EDGE + (255,), width=2 * S)
    draw_rrect(d, [sx1 + 146 * S, cy1 + 48 * S, sx1 + 300 * S, cy1 + 68 * S], 5 * S, fill=BAR_STRONG + (255,))
    draw_rrect(d, [sx1 + 146 * S, cy1 + 80 * S, sx1 + 340 * S, cy1 + 94 * S], 4 * S, fill=BAR_SOFT + (255,))
    d.line([(sx1 + 58 * S, cy1 + 138 * S), (sx2 - 58 * S, cy1 + 138 * S)], fill=HAIRLINE + (255,), width=2 * S)
    # Amber highlighted snippet row
    draw_rrect(d, [sx1 + 54 * S, cy1 + 174 * S, sx2 - 54 * S, cy1 + 230 * S], 10 * S, fill=AMBER_TINT + (220,), outline=AMBER_GLOW + (150,), width=1 * S)
    draw_rrect(d, [sx1 + 72 * S, cy1 + 194 * S, sx2 - 96 * S, cy1 + 210 * S], 4 * S, fill=BAR_STRONG + (255,))
    # Body lines
    draw_rrect(d, [sx1 + 58 * S, cy1 + 266 * S, sx2 - 64 * S, cy1 + 282 * S], 4 * S, fill=BAR_SOFT + (255,))
    draw_rrect(d, [sx1 + 58 * S, cy1 + 300 * S, sx2 - 110 * S, cy1 + 316 * S], 4 * S, fill=BAR_SOFT + (255,))

    # Secondary quiet card
    draw_rrect(d, [sx1 + 28 * S, cy2 + 28 * S, sx2 - 28 * S, cy2 + 192 * S], 22 * S, fill=CODE_BG + (255,), outline=HAIRLINE + (255,), width=2 * S)
    draw_rrect(d, [sx1 + 58 * S, cy2 + 72 * S, sx2 - 120 * S, cy2 + 90 * S], 4 * S, fill=BAR_SOFT + (255,))
    draw_rrect(d, [sx1 + 58 * S, cy2 + 114 * S, sx2 - 180 * S, cy2 + 132 * S], 4 * S, fill=BAR_SOFT + (255,))

    # Bottom thumb-zone amber CTA
    draw_rrect(d, [sx1 + 32 * S, sy2 - 134 * S, sx2 - 32 * S, sy2 - 60 * S], 18 * S, fill=AMBER + (255,))
    # Home indicator pill
    draw_rrect(d, [(pw - 170 * S) // 2, sy2 - 24 * S, (pw + 170 * S) // 2, sy2 - 16 * S], 4 * S, fill=BAR_SOFT + (255,))

    canvas = make_backdrop(W, H, (420, 1080, 1260, 1980), glow_alpha=72)
    src_quad = [(0, 0), (pw, 0), (pw, ph), (0, ph)]
    dst_quad = [(236, 338), (854, 378), (848, 1546), (236, 1592)]
    warped = phone.transform((W, H), Image.Transform.PERSPECTIVE, find_coeffs(dst_quad, src_quad), Image.Resampling.BICUBIC)
    canvas.alpha_composite(warped)
    canvas.convert("RGB").save(OUT / "05-phone-app.png")


def build_06_tablet_landscape():
    """Real horizontal iPad frame (landscape) with clean two-column dark UI."""
    W, H, S = 1920, 1080, 2
    tw, th = 1420 * S, 960 * S
    tab = Image.new("RGBA", (tw, th), (0, 0, 0, 0))
    d = ImageDraw.Draw(tab)

    # Outer real aluminum tablet chassis + uniform dark bezel + landscape top camera dot
    draw_rrect(d, [6, 6, tw - 6, th - 6], 54 * S, fill=DEVICE_BODY + (255,), outline=DEVICE_EDGE + (255,), width=4 * S)
    draw_rrect(d, [22 * S, 22 * S, tw - 22 * S, th - 22 * S], 42 * S, fill=DEVICE_BEZEL + (255,))
    # Front camera centered in top landscape bezel
    d.ellipse([tw // 2 - 7 * S, 31 * S, tw // 2 + 7 * S, 45 * S], fill=(42, 46, 56, 255))

    sx1, sy1, sx2, sy2 = 54 * S, 54 * S, tw - 54 * S, th - 54 * S
    draw_rrect(d, [sx1, sy1, sx2, sy2], 24 * S, fill=WIN_BG + (255,))

    # Slim top bar inside tablet display
    d.line([(sx1, sy1 + 66 * S), (sx2, sy1 + 66 * S)], fill=HAIRLINE + (255,), width=2 * S)
    d.ellipse([sx1 + 26 * S, sy1 + 25 * S, sx1 + 42 * S, sy1 + 41 * S], fill=GREEN + (255,))
    draw_rrect(d, [sx1 + 58 * S, sy1 + 26 * S, sx1 + 162 * S, sy1 + 40 * S], 4 * S, fill=BAR_STRONG + (255,))
    draw_rrect(d, [sx1 + 174 * S, sy1 + 26 * S, sx1 + 248 * S, sy1 + 40 * S], 4 * S, fill=AMBER + (255,))
    draw_rrect(d, [sx2 - 110 * S, sy1 + 15 * S, sx2 - 74 * S, sy1 + 51 * S], 8 * S, fill=AVATAR_SLOT + (255,), outline=AVATAR_EDGE + (255,), width=2 * S)
    draw_rrect(d, [sx2 - 64 * S, sy1 + 15 * S, sx2 - 28 * S, sy1 + 51 * S], 8 * S, fill=AVATAR_SLOT + (255,), outline=AVATAR_EDGE + (255,), width=2 * S)

    # Two-column landscape split inside screen
    split_x = sx1 + 780 * S
    # Left column
    lx = sx1 + 44 * S
    draw_rrect(d, [lx, sy1 + 114 * S, lx + 210 * S, sy1 + 128 * S], 4 * S, fill=BAR_SOFT + (255,))
    draw_rrect(d, [lx, sy1 + 150 * S, split_x - 60 * S, sy1 + 200 * S], 8 * S, fill=BAR_STRONG + (255,))
    draw_rrect(d, [lx, sy1 + 232 * S, lx + 56 * S, sy1 + 288 * S], 12 * S, fill=AVATAR_SLOT + (255,), outline=AVATAR_EDGE + (255,), width=2 * S)
    draw_rrect(d, [lx + 74 * S, sy1 + 250 * S, lx + 206 * S, sy1 + 270 * S], 5 * S, fill=BAR_STRONG + (255,))
    draw_rrect(d, [lx, sy1 + 332 * S, split_x - 44 * S, sy2 - 64 * S], 16 * S, fill=CODE_BG + (255,), outline=HAIRLINE + (255,), width=2 * S)
    for i, y in enumerate([384, 444, 512, 580]):
        if i == 2:
            draw_rrect(d, [lx + 18 * S, sy1 + (y - 16) * S, split_x - 62 * S, sy1 + (y + 34) * S], 8 * S, fill=AMBER_TINT + (220,), outline=AMBER_GLOW + (150,), width=1 * S)
            draw_rrect(d, [lx + 42 * S, sy1 + y * S, split_x - 110 * S, sy1 + (y + 18) * S], 4 * S, fill=BAR_STRONG + (255,))
        else:
            wbar = [420, 320, 480, 260][i]
            draw_rrect(d, [lx + 42 * S, sy1 + y * S, lx + (42 + wbar) * S, sy1 + (y + 18) * S], 4 * S, fill=BAR_SOFT + (255,))

    # Right column flat card (coplanar, NOT sticking out of bezel!)
    rx1, ry1, rx2, ry2 = split_x + 12 * S, sy1 + 114 * S, sx2 - 36 * S, sy2 - 64 * S
    draw_rrect(d, [rx1, ry1, rx2, ry2], 20 * S, fill=CARD_BG + (255,), outline=CARD_EDGE + (255,), width=2 * S)
    draw_rrect(d, [rx1 + 34 * S, ry1 + 38 * S, rx1 + 104 * S, ry1 + 108 * S], 14 * S, fill=AVATAR_SLOT + (255,), outline=AVATAR_EDGE + (255,), width=2 * S)
    draw_rrect(d, [rx1 + 124 * S, ry1 + 52 * S, rx2 - 44 * S, ry1 + 72 * S], 5 * S, fill=BAR_STRONG + (255,))
    draw_rrect(d, [rx1 + 124 * S, ry1 + 84 * S, rx2 - 90 * S, ry1 + 98 * S], 4 * S, fill=BAR_SOFT + (255,))
    d.line([(rx1 + 34 * S, ry1 + 144 * S), (rx2 - 34 * S, ry1 + 144 * S)], fill=HAIRLINE + (255,), width=2 * S)
    for y in [186, 224, 262, 314]:
        draw_rrect(d, [rx1 + 34 * S, ry1 + y * S, rx2 - (60 if y == 314 else 38) * S, ry1 + (y + 16) * S], 4 * S, fill=BAR_SOFT + (255,))
    draw_rrect(d, [rx1 + 34 * S, ry2 - 102 * S, rx2 - 34 * S, ry2 - 36 * S], 14 * S, fill=AMBER + (255,))

    # Leader line bridging left highlighted row to right column card
    dot_x, dot_y = split_x - 86 * S, sy1 + 521 * S
    d.line([(dot_x, dot_y), (rx1, dot_y)], fill=AMBER + (255,), width=4 * S)
    d.ellipse([dot_x - 8 * S, dot_y - 8 * S, dot_x + 8 * S, dot_y + 8 * S], fill=AMBER + (255,))

    canvas = make_backdrop(W, H, (1120, 460, 2100, 1260), glow_alpha=68)
    src_quad = [(0, 0), (tw, 0), (tw, th), (0, th)]
    dst_quad = [(266, 98), (1658, 152), (1658, 922), (266, 976)]
    warped = tab.transform((W, H), Image.Transform.PERSPECTIVE, find_coeffs(dst_quad, src_quad), Image.Resampling.BICUBIC)
    canvas.alpha_composite(warped)
    canvas.convert("RGB").save(OUT / "06-tablet-landscape.png")


def build_contact_sheet():
    """Overview sheet displaying all six text-free dark color-coded wireframes."""
    from PIL import ImageFont
    files = [
        ("01-research-in-context.png", "01  Flat window + overlay", "Pop-up card with amber leader line"),
        ("02-desktop-window.png", "02  Desktop window (no overlay)", "Single flat canvas + bottom amber CTA"),
        ("03-modal-dialog.png", "03  Modal dialog", "Centered card over dimmed flat window"),
        ("04-three-stage-flow.png", "04  Three-stage flow", "Horizontal card sequence, no overlay"),
        ("05-phone-app.png", "05  Phone app", "Real phone bezel + rounded-rect avatars"),
        ("06-tablet-landscape.png", "06  Tablet landscape", "Real iPad bezel + two-column UI"),
    ]
    W, pad, gap, cw, ch = 1920, 48, 28, 590, 332
    label_h = 56
    hdr_h = 104
    H = hdr_h + pad + 2 * (ch + label_h) + gap + 24
    sheet = Image.new("RGB", (W, H), (12, 13, 16))
    d = ImageDraw.Draw(sheet)

    def font(sz, bold=False):
        cands = [r"C:\Windows\Fonts\segoeuib.ttf" if bold else r"C:\Windows\Fonts\segoeui.ttf",
                 r"C:\Windows\Fonts\arialbd.ttf" if bold else r"C:\Windows\Fonts\arial.ttf"]
        for p in cands:
            if Path(p).exists():
                return ImageFont.truetype(p, sz)
        return ImageFont.load_default()

    d.ellipse([pad, 34, pad + 12, 46], fill=GREEN)
    d.text((pad + 22, 27), "runvil / wireframes", fill=(246, 242, 234), font=font(20, True))
    d.text((pad, 62), "Six dark color-coded, text-free, avatar-free layout guides (all avatars are rounded rectangles)", fill=BAR_STRONG, font=font(15))
    d.line([(pad, 92), (W - pad, 92)], fill=HAIRLINE, width=1)

    for i, (fname, title, sub) in enumerate(files):
        r, c = divmod(i, 3)
        x = pad + c * (cw + gap)
        y = hdr_h + 18 + r * (ch + label_h + gap)
        draw_rrect(d, [x, y, x + cw, y + ch + label_h], 12, fill=WIN_BG, outline=HAIRLINE, width=1)
        with Image.open(OUT / fname) as im:
            im = im.convert("RGB")
            scale = min((cw - 12) / im.width, (ch - 12) / im.height)
            nw, nh = int(im.width * scale), int(im.height * scale)
            im_r = im.resize((nw, nh), Image.Resampling.LANCZOS)
            ox = x + (cw - nw) // 2
            oy = y + 6 + (ch - nh) // 2
            sheet.paste(im_r, (ox, oy))
        d.text((x + 14, y + ch + 8), title, fill=(246, 242, 234), font=font(16, True))
        d.text((x + 14, y + ch + 31), sub, fill=BAR_STRONG, font=font(13))

    sheet.save(OUT / "wireframe-sheet.png")


if __name__ == "__main__":
    build_01_research_in_context()
    build_02_desktop_window()
    build_03_modal_dialog()
    build_04_three_stage_flow()
    build_05_phone_app()
    build_06_tablet_landscape()
    build_contact_sheet()
    print("Generated all 6 wireframes + wireframe-sheet.png in", OUT)
