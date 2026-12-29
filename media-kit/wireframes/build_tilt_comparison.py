"""Generate a side-by-side tilt comparison (left-closer vs right-closer) for Runvil wireframes."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import importlib.util
import sys

HERE = Path(__file__).parent
spec = importlib.util.spec_from_file_location("bw", HERE / "build_wireframes.py")
bw = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bw)


def make_tilted(build_fn_name, tilt="left"):
    # Reuse the exact drawing logic by temporarily intercepting dst_quad + glow_box
    W, H, S = 1920, 1080, 2

    def quad_for(kind, tilt):
        if kind == "01":
            if tilt == "left":
                return [(186, 86), (1740, 152), (1740, 916), (186, 976)], (1180, 460, 2120, 1280)
            return [(180, 152), (1734, 86), (1734, 976), (180, 916)], (-200, 460, 740, 1280)
        if kind == "02":
            if tilt == "left":
                return [(194, 92), (1736, 150), (1736, 922), (194, 978)], (1240, 480, 2120, 1240)
            return [(184, 150), (1726, 92), (1726, 978), (184, 922)], (-200, 480, 680, 1240)
        # 06 tablet
        if tilt == "left":
            return [(266, 98), (1658, 152), (1658, 922), (266, 976)], (1120, 460, 2100, 1260)
        return [(262, 152), (1654, 98), (1654, 976), (262, 922)], (-180, 460, 800, 1260)

    dst_quad, glow_box = quad_for(build_fn_name, tilt)

    # Patch Image.save momentarily to capture the pre-saved RGB? Simpler: save to tmp then read,
    # Wait - better to warp the exact flat image using the same helper logic.
    orig_find = bw.find_coeffs
    orig_bg = bw.make_backdrop

    def patched_find(pb, pa):
        return orig_find(dst_quad, pa)

    def patched_bg(w, h, gb=None, glow_alpha=72):
        return orig_bg(w, h, glow_box, glow_alpha=glow_alpha)

    bw.find_coeffs = patched_find
    bw.make_backdrop = patched_bg

    # Redirect output path via temp dir
    tmp = HERE / "_tmp_tilt"
    tmp.mkdir(exist_ok=True)
    orig_out = bw.OUT
    bw.OUT = tmp
    try:
        if build_fn_name == "01":
            bw.build_01_research_in_context()
            fn = tmp / "01-research-in-context.png"
        elif build_fn_name == "02":
            bw.build_02_desktop_window()
            fn = tmp / "02-desktop-window.png"
        else:
            bw.build_06_tablet_landscape()
            fn = tmp / "06-tablet-landscape.png"
        with Image.open(fn) as im:
            return im.convert("RGB").copy()
    finally:
        bw.OUT = orig_out
        bw.find_coeffs = orig_find
        bw.make_backdrop = orig_bg


def font(sz, bold=False):
    cands = [
        r"C:\Windows\Fonts\segoeuib.ttf" if bold else r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arialbd.ttf" if bold else r"C:\Windows\Fonts\arial.ttf",
    ]
    for p in cands:
        if Path(p).exists():
            return ImageFont.truetype(p, sz)
    return ImageFont.load_default()


def main():
    rows = [
        ("01", "01  Flat window + overlay", "Right-closer gives the pop-up card more visual weight and legibility"),
        ("02", "02  Desktop window (no overlay)", "Left-closer leads with headline; right-closer puts focal weight toward bottom-right CTA"),
        ("06", "06  Tablet landscape", "Right-closer emphasizes the right-hand review panel and primary button"),
    ]
    W, pad, gap = 1920, 48, 30
    cw = (W - 2 * pad - gap) // 2
    ch = int(cw * 9 / 16)
    hdr_h = 104
    row_lbl = 36
    H = hdr_h + 24 + len(rows) * (row_lbl + ch + 30) + 16
    sheet = Image.new("RGB", (W, H), (12, 13, 16))
    d = ImageDraw.Draw(sheet)

    d.ellipse([pad, 34, pad + 12, 46], fill=bw.GREEN)
    d.text((pad + 22, 27), "runvil / wireframes / tilt comparison", fill=(246, 242, 234), font=font(20, True))
    d.text((pad, 62), "Left-closer (current) vs right-closer (reversed angle) across three key layouts", fill=bw.BAR_STRONG, font=font(15))
    d.line([(pad, 92), (W - pad, 92)], fill=bw.HAIRLINE, width=1)

    y = hdr_h + 20
    for code, title, note in rows:
        d.text((pad, y), title, fill=(246, 242, 234), font=font(16, True))
        tw = d.textlength(title, font=font(16, True))
        d.text((pad + tw + 18, y + 2), note, fill=bw.BAR_STRONG, font=font(13))
        y += row_lbl
        for idx, (tilt, badge) in enumerate([("left", "LEFT-CLOSER (current)"), ("right", "RIGHT-CLOSER (reversed)")]):
            im = make_tilted(code, tilt)
            im_r = im.resize((cw - 8, ch - 8), Image.Resampling.LANCZOS)
            x = pad + idx * (cw + gap)
            outline = bw.AMBER if tilt == "right" else bw.HAIRLINE
            d.rounded_rectangle([x, y, x + cw, y + ch], radius=12, fill=bw.WIN_BG, outline=outline, width=2 if tilt == "right" else 1)
            sheet.paste(im_r, (x + 4, y + 4))
            # Small top-right pill badge
            f_b = font(11, True)
            bw_px = d.textlength(badge, font=f_b) + 18
            bx = x + cw - bw_px - 14
            by = y + 12
            d.rounded_rectangle([bx, by, bx + bw_px, by + 22], radius=6, fill=(20, 21, 26), outline=outline, width=1)
            d.text((bx + 9, by + 4), badge, fill=bw.AMBER if tilt == "right" else bw.BAR_STRONG, font=f_b)
        y += ch + 30

    # Clean up temp folder
    tmp = HERE / "_tmp_tilt"
    if tmp.exists():
        for p in tmp.iterdir():
            p.unlink()
        tmp.rmdir()

    out = HERE.parent / ".preview" / "tilt-comparison.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out)
    print("Saved", out, sheet.size)


if __name__ == "__main__":
    main()
