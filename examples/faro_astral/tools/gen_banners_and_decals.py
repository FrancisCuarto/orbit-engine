import math
import os
import tempfile
import random
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ASSETS_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
DECALS_DIR = os.path.join(tempfile.gettempdir(), "faro_astral", "decals")
os.makedirs(ASSETS_DIR, exist_ok=True)
os.makedirs(DECALS_DIR, exist_ok=True)

FONT_SERIF_BOLD = "/usr/share/fonts/truetype/noto/NotoSerif-Bold.ttf"
FONT_SERIF_REG = "/usr/share/fonts/truetype/noto/NotoSerif-Regular.ttf"
FONT_SERIF_ITALIC = "/usr/share/fonts/truetype/noto/NotoSerif-Italic.ttf"
FONT_SANS_BOLD = "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"
FONT_SANS_REG = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"


def draw_star_4(draw, cx, cy, r_outer, r_inner, fill):
    pts = []
    for i in range(8):
        ang = i * math.pi / 4.0 - math.pi / 2.0
        r = r_outer if i % 2 == 0 else r_inner
        pts.append((cx + r * math.cos(ang), cy + r * math.sin(ang)))
    draw.polygon(pts, fill=fill)


def draw_star_8(draw, cx, cy, r_outer, r_mid, r_inner, fill):
    pts = []
    for i in range(16):
        ang = i * math.pi / 8.0 - math.pi / 2.0
        if i % 4 == 0:
            r = r_outer
        elif i % 2 == 0:
            r = r_mid
        else:
            r = r_inner
        pts.append((cx + r * math.cos(ang), cy + r * math.sin(ang)))
    draw.polygon(pts, fill=fill)


def draw_ornate_frame(img, margin=20, gold_bright=(255, 214, 112, 255), gold_mid=(205, 152, 58, 255), gold_dark=(110, 74, 24, 255)):
    w, h = img.size
    draw = ImageDraw.Draw(img)
    # Outer dark bronze bevel
    draw.rounded_rectangle([margin - 4, margin - 4, w - margin + 4, h - margin + 4], radius=18, outline=gold_dark, width=6)
    # Main gold frame
    draw.rounded_rectangle([margin, margin, w - margin, h - margin], radius=16, outline=gold_bright, width=4)
    # Inner thin line
    m2 = margin + 12
    draw.rounded_rectangle([m2, m2, w - m2, h - m2], radius=10, outline=gold_mid, width=2)
    # Corner rosettes & brackets
    corners = [(margin + 18, margin + 18), (w - margin - 18, margin + 18),
               (margin + 18, h - margin - 18), (w - margin - 18, h - margin - 18)]
    for cx, cy in corners:
        draw.ellipse([cx - 16, cy - 16, cx + 16, cy + 16], fill=(22, 31, 62, 255), outline=gold_bright, width=3)
        draw_star_4(draw, cx, cy, 11, 4, gold_bright)
        draw.ellipse([cx - 3, cy - 3, cx + 3, cy + 3], fill=(100, 247, 255, 255))
    # Mid-edge accents
    for mx, my in [(w // 2, margin), (w // 2, h - margin), (margin, h // 2), (w - margin, h // 2)]:
        draw.ellipse([mx - 8, my - 8, mx + 8, my + 8], fill=gold_dark, outline=gold_bright, width=2)
        draw.ellipse([mx - 3, my - 3, mx + 3, my + 3], fill=(255, 245, 200, 255))


def make_sky_background(w, h, seed=42, warm_center=False):
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    nx = (xx - w * 0.5) / (w * 0.5)
    ny = (yy - h * 0.5) / (h * 0.5)
    rad = np.sqrt(nx * nx * 0.7 + ny * ny * 1.1)
    # Base indigo night gradient
    r = np.clip(14 + (1.0 - np.clip(rad, 0, 1.3) / 1.3) * 26 + (1.0 - yy / h) * 10, 0, 255)
    g = np.clip(20 + (1.0 - np.clip(rad, 0, 1.3) / 1.3) * 38 + (1.0 - yy / h) * 14, 0, 255)
    b = np.clip(46 + (1.0 - np.clip(rad, 0, 1.3) / 1.3) * 62 + (1.0 - yy / h) * 18, 0, 255)
    if warm_center:
        glow = np.exp(-(nx * nx * 2.2 + (ny + 0.1) ** 2 * 3.0))
        r = np.clip(r + glow * 70, 0, 255)
        g = np.clip(g + glow * 52, 0, 255)
        b = np.clip(b + glow * 22, 0, 255)
    else:
        # Cyan nebula glow near upper center
        glow = np.exp(-(nx * nx * 2.4 + (ny + 0.22) ** 2 * 3.8))
        r = np.clip(r + glow * 28, 0, 255)
        g = np.clip(g + glow * 76, 0, 255)
        b = np.clip(b + glow * 92, 0, 255)

    # Subtle radial vignette
    vig = np.clip(1.0 - 0.35 * (rad ** 2), 0.55, 1.0)
    rgba = np.zeros((h, w, 4), dtype=np.uint8)
    rgba[..., 0] = (r * vig).astype(np.uint8)
    rgba[..., 1] = (g * vig).astype(np.uint8)
    rgba[..., 2] = (b * vig).astype(np.uint8)
    rgba[..., 3] = 255
    img = Image.fromarray(rgba, mode="RGBA")

    # Starfield + subtle constellation arcs
    rng = random.Random(seed)
    overlay = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    od = ImageDraw.Draw(overlay)
    # Astrolabe arcs in background
    cx, cy = w // 2, int(h * 0.46)
    for rad_c, col in [(185, (100, 247, 255, 28)), (230, (255, 209, 102, 34)), (290, (255, 209, 102, 22)), (370, (100, 247, 255, 18))]:
        od.ellipse([cx - rad_c, cy - rad_c, cx + rad_c, cy + rad_c], outline=col, width=2)
    # Degree ticks on middle ring
    for deg in range(0, 360, 10):
        a = math.radians(deg)
        r0 = 224 if deg % 30 == 0 else 227
        r1 = 236
        od.line([(cx + r0 * math.cos(a), cy + r0 * math.sin(a)),
                 (cx + r1 * math.cos(a), cy + r1 * math.sin(a))],
                fill=(255, 209, 102, 55), width=2 if deg % 30 == 0 else 1)

    # Stars
    for _ in range(150):
        sx = rng.randint(36, w - 36)
        sy = rng.randint(36, h - 36)
        sr = rng.choice([1, 1, 1, 2, 2, 3])
        alpha = rng.randint(90, 230)
        tint = rng.choice([(255, 250, 230, alpha), (160, 245, 255, alpha), (255, 220, 140, alpha)])
        od.ellipse([sx - sr, sy - sr, sx + sr, sy + sr], fill=tint)
        if sr == 3:
            draw_star_4(od, sx, sy, 8, 2, (255, 248, 225, alpha))

    img = Image.alpha_composite(img, overlay)
    return img


def generate_title_banner():
    w, h = 1024, 512
    img = make_sky_background(w, h, seed=101, warm_center=False)

    # Soft lighthouse beam rays from upper-center beacon
    beams = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    bd = ImageDraw.Draw(beams)
    bx, by = w // 2, 114
    for angle, spread, alpha in [(-24, 9, 44), (24, 9, 44), (-162, 11, 36), (162, 11, 36), (-90, 14, 30)]:
        a1 = math.radians(angle - spread)
        a2 = math.radians(angle + spread)
        dist = 460
        bd.polygon([
            (bx, by),
            (bx + dist * math.cos(a1), by + dist * math.sin(a1)),
            (bx + dist * math.cos(a2), by + dist * math.sin(a2)),
        ], fill=(100, 247, 255, alpha))
    # Halo glow behind beacon star
    bd.ellipse([bx - 64, by - 64, bx + 64, by + 64], fill=(100, 247, 255, 72))
    bd.ellipse([bx - 36, by - 36, bx + 36, by + 36], fill=(255, 230, 150, 110))
    beams = beams.filter(ImageFilter.GaussianBlur(radius=14))
    img = Image.alpha_composite(img, beams)

    # Crisp celestial beacon emblem
    d = ImageDraw.Draw(img)
    d.ellipse([bx - 42, by - 42, bx + 42, by + 42], outline=(255, 209, 102, 220), width=3)
    d.ellipse([bx - 30, by - 30, bx + 30, by + 30], outline=(100, 247, 255, 180), width=2)
    draw_star_8(d, bx, by, 38, 22, 9, (255, 222, 128, 255))
    draw_star_4(d, bx, by, 24, 6, (230, 255, 255, 255))
    d.ellipse([bx - 8, by - 8, bx + 8, by + 8], fill=(255, 255, 255, 255))

    # Title glow layer
    font_title = ImageFont.truetype(FONT_SERIF_BOLD, 88)
    title_text = "FARO ASTRAL"
    tb = d.textbbox((0, 0), title_text, font=font_title)
    tw = tb[2] - tb[0]
    tx = (w - tw) // 2
    ty = 178

    glow_txt = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow_txt)
    gd.text((tx, ty), title_text, font=font_title, fill=(100, 247, 255, 165))
    glow_txt = glow_txt.filter(ImageFilter.GaussianBlur(radius=10))
    img = Image.alpha_composite(img, glow_txt)

    d = ImageDraw.Draw(img)
    # Dark engraved drop shadow
    for ox, oy in [(0, 5), (3, 4), (-2, 4)]:
        d.text((tx + ox, ty + oy), title_text, font=font_title, fill=(10, 14, 30, 220))
    # Main gilded title text (simulate subtle gold gradient via mask)
    title_mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(title_mask).text((tx, ty), title_text, font=font_title, fill=255)
    grad = np.zeros((h, w, 4), dtype=np.uint8)
    yy = np.arange(h, dtype=np.float32)[:, None]
    t = np.clip((yy - ty) / 86.0, 0.0, 1.0)
    grad[..., 0] = (255 * (1 - t) + 235 * t).astype(np.uint8)
    grad[..., 1] = (248 * (1 - t) + 186 * t).astype(np.uint8)
    grad[..., 2] = (224 * (1 - t) + 86 * t).astype(np.uint8)
    grad[..., 3] = np.array(title_mask)
    img = Image.alpha_composite(img, Image.fromarray(grad, mode="RGBA"))

    # Decorative divider with center diamond
    d = ImageDraw.Draw(img)
    div_y = 296
    d.line([(160, div_y), (w // 2 - 26, div_y)], fill=(255, 209, 102, 210), width=3)
    d.line([(w // 2 + 26, div_y), (w - 160, div_y)], fill=(255, 209, 102, 210), width=3)
    d.line([(210, div_y + 6), (w // 2 - 42, div_y + 6)], fill=(100, 247, 255, 120), width=1)
    d.line([(w // 2 + 42, div_y + 6), (w - 210, div_y + 6)], fill=(100, 247, 255, 120), width=1)
    draw_star_4(d, w // 2, div_y, 16, 6, (100, 247, 255, 255))
    draw_star_4(d, w // 2, div_y, 9, 3, (255, 255, 255, 255))

    # Subtitle poetic tagline
    font_tag = ImageFont.truetype(FONT_SERIF_ITALIC, 26)
    tag = "Despierta las islas flotantes y enciende la luz celestial"
    bb = d.textbbox((0, 0), tag, font=font_tag)
    d.text(((w - (bb[2] - bb[0])) // 2, 322), tag, font=font_tag, fill=(195, 232, 248, 235))

    # Controls pill box for maximum legibility
    pill_box = [76, 376, w - 76, 444]
    d.rounded_rectangle(pill_box, radius=14, fill=(15, 22, 46, 225), outline=(218, 174, 82, 220), width=2)
    font_ctrl = ImageFont.truetype(FONT_SANS_BOLD, 22)
    ctrl_text = "WASD / Flechas: Mover · Espacio: Saltar · E: Activar — Cruzá el portal"
    cb = d.textbbox((0, 0), ctrl_text, font=font_ctrl)
    cx_t = (w - (cb[2] - cb[0])) // 2
    cy_t = 376 + (68 - (cb[3] - cb[1])) // 2 - cb[1]
    d.text((cx_t, cy_t + 2), ctrl_text, font=font_ctrl, fill=(6, 10, 24, 210))
    d.text((cx_t, cy_t), ctrl_text, font=font_ctrl, fill=(252, 244, 214, 255))

    draw_ornate_frame(img, margin=20)
    out = os.path.join(ASSETS_DIR, "title_banner.png")
    img.save(out, "PNG")
    print(f"Saved {out} ({img.size})")


def generate_summit_plaque():
    w, h = 1024, 512
    img = make_sky_background(w, h, seed=202, warm_center=True)

    # Rich engraved bronze-gold inner tablet plate
    tablet = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    td = ImageDraw.Draw(tablet)
    td.rounded_rectangle([44, 44, w - 44, h - 44], radius=20, fill=(24, 30, 56, 210), outline=(255, 209, 102, 240), width=4)
    td.rounded_rectangle([58, 58, w - 58, h - 58], radius=14, outline=(190, 138, 48, 210), width=2)
    img = Image.alpha_composite(img, tablet)

    # Warm radiant sunburst behind summit emblem
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    bx, by = w // 2, 136
    for i in range(12):
        a1 = math.radians(i * 30 - 5)
        a2 = math.radians(i * 30 + 5)
        gd.polygon([(bx, by), (bx + 150 * math.cos(a1), by + 150 * math.sin(a1)),
                    (bx + 150 * math.cos(a2), by + 150 * math.sin(a2))], fill=(255, 215, 110, 58))
    gd.ellipse([bx - 56, by - 56, bx + 56, by + 56], fill=(255, 209, 102, 115))
    glow = glow.filter(ImageFilter.GaussianBlur(radius=10))
    img = Image.alpha_composite(img, glow)

    d = ImageDraw.Draw(img)
    # Crest emblem: astrolabe rings + golden star
    d.ellipse([bx - 52, by - 52, bx + 52, by + 52], outline=(255, 218, 120, 240), width=3)
    d.ellipse([bx - 38, by - 38, bx + 38, by + 38], outline=(100, 247, 255, 200), width=2)
    draw_star_8(d, bx, by, 44, 24, 10, (255, 224, 125, 255))
    draw_star_4(d, bx, by, 26, 7, (255, 252, 232, 255))
    d.ellipse([bx - 9, by - 9, bx + 9, by + 9], fill=(100, 247, 255, 255))

    # Side laurel/compass ornaments
    for side in (-1, 1):
        ox = w // 2 + side * 340
        oy = 136
        d.ellipse([ox - 24, oy - 24, ox + 24, oy + 24], outline=(224, 174, 72, 200), width=2)
        draw_star_4(d, ox, oy, 18, 5, (255, 212, 110, 230))
        d.line([(w // 2 + side * 72, oy), (ox - side * 32, oy)], fill=(224, 174, 72, 190), width=2)

    # Engraved golden heading
    font_h1 = ImageFont.truetype(FONT_SERIF_BOLD, 56)
    h1 = "ALTAR DEL FARO ASTRAL"
    b1 = d.textbbox((0, 0), h1, font=font_h1)
    x1 = (w - (b1[2] - b1[0])) // 2
    y1 = 218
    d.text((x1, y1 + 4), h1, font=font_h1, fill=(10, 12, 26, 220))
    d.text((x1, y1), h1, font=font_h1, fill=(255, 222, 128, 255))

    # Divider
    div_y = 300
    d.line([(170, div_y), (w // 2 - 22, div_y)], fill=(255, 209, 102, 220), width=3)
    d.line([(w // 2 + 22, div_y), (w - 170, div_y)], fill=(255, 209, 102, 220), width=3)
    draw_star_4(d, w // 2, div_y, 13, 5, (100, 247, 255, 255))

    # Inscription lines
    font_sub = ImageFont.truetype(FONT_SERIF_ITALIC, 28)
    sub1 = "«Donde la luz de las estrellas vuelve a guiar a los navegantes»"
    bs1 = d.textbbox((0, 0), sub1, font=font_sub)
    d.text(((w - (bs1[2] - bs1[0])) // 2, 326), sub1, font=font_sub, fill=(238, 234, 216, 245))

    font_foot = ImageFont.truetype(FONT_SANS_BOLD, 21)
    foot = "REÚNE LOS FRAGMENTOS ASTRALES · ENCIENDE EL FARO CON [E]"
    bf = d.textbbox((0, 0), foot, font=font_foot)
    d.text(((w - (bf[2] - bf[0])) // 2, 392), foot, font=font_foot, fill=(132, 244, 255, 245))

    draw_ornate_frame(img, margin=20)
    out = os.path.join(ASSETS_DIR, "summit_plaque.png")
    img.save(out, "PNG")
    print(f"Saved {out} ({img.size})")


def generate_decals():
    # 1. Island top stone paving & golden geometric border decal (1024x1024)
    s = 1024
    rng = np.random.default_rng(7)
    yy, xx = np.mgrid[0:s, 0:s].astype(np.float32) / s
    # Subtle multi-frequency stone variation
    grain = (
        0.5 * np.sin(xx * 29.0 + np.cos(yy * 23.0))
        + 0.3 * np.cos(yy * 47.0 - np.sin(xx * 37.0))
        + rng.normal(0, 0.35, (s, s))
    )
    grain = np.clip(grain * 8.0, -14, 14)
    # Warm carved limestone base
    base_r = np.clip(218 + grain - 20 * np.hypot(xx - 0.5, yy - 0.5), 140, 245)
    base_g = np.clip(206 + grain - 20 * np.hypot(xx - 0.5, yy - 0.5), 132, 236)
    base_b = np.clip(184 + grain - 14 * np.hypot(xx - 0.5, yy - 0.5), 120, 220)
    arr = np.stack([base_r, base_g, base_b, np.full((s, s), 255)], axis=-1).astype(np.uint8)
    img = Image.fromarray(arr, mode="RGBA")
    d = ImageDraw.Draw(img)

    # Subtle ashlar stone tile joints (4x4 grid with dark bevel and bright edge)
    for i in range(1, 4):
        pos = i * (s // 4)
        d.line([(pos, 48), (pos, s - 48)], fill=(120, 112, 102, 255), width=5)
        d.line([(pos + 4, 48), (pos + 4, s - 48)], fill=(242, 234, 218, 220), width=2)
        d.line([(48, pos), (s - 48, pos)], fill=(120, 112, 102, 255), width=5)
        d.line([(48, pos + 4), (s - 48, pos + 4)], fill=(242, 234, 218, 220), width=2)

    # Outer beveled stone edge highlight + shadow
    d.rectangle([0, 0, s - 1, s - 1], outline=(105, 98, 96, 255), width=16)
    d.rectangle([16, 16, s - 17, s - 17], outline=(244, 236, 220, 255), width=6)

    # Ornate golden geometric border inlay
    m = 56
    d.rectangle([m - 6, m - 6, s - m + 6, s - m + 6], outline=(84, 62, 34, 255), width=14)
    d.rectangle([m, m, s - m, s - m], outline=(240, 192, 84, 255), width=8)
    d.rectangle([m + 20, m + 20, s - m - 20, s - m - 20], outline=(196, 148, 56, 255), width=4)
    # Corner geometric squares + stars
    for cx, cy in [(m + 10, m + 10), (s - m - 10, m + 10), (m + 10, s - m - 10), (s - m - 10, s - m - 10)]:
        d.rectangle([cx - 28, cy - 28, cx + 28, cy + 28], fill=(56, 58, 76, 255), outline=(255, 209, 102, 255), width=5)
        draw_star_4(d, cx, cy, 18, 6, (255, 225, 130, 255))

    # Center subtle carved compass medallion
    c = s // 2
    d.ellipse([c - 150, c - 150, c + 150, c + 150], outline=(112, 102, 92, 220), width=6)
    d.ellipse([c - 134, c - 134, c + 134, c + 134], outline=(235, 188, 82, 240), width=6)
    d.ellipse([c - 90, c - 90, c + 90, c + 90], outline=(198, 152, 62, 200), width=3)
    draw_star_8(d, c, c, 120, 72, 28, (238, 194, 88, 200))
    d.ellipse([c - 22, c - 22, c + 22, c + 22], fill=(42, 52, 86, 255), outline=(255, 214, 112, 255), width=4)
    draw_star_4(d, c, c, 14, 5, (120, 244, 255, 255))

    img.save(os.path.join(DECALS_DIR, "island_top_decal.png"), "PNG")

    # 2. Bridge platform golden compass rose decal (1024x1024)
    img2 = Image.new("RGBA", (s, s), (42, 48, 78, 255))
    d2 = ImageDraw.Draw(img2)
    # Brushed bronze outer frame
    d2.rectangle([0, 0, s - 1, s - 1], fill=(158, 106, 54, 255))
    d2.rectangle([28, 28, s - 29, s - 29], fill=(92, 60, 32, 255), outline=(245, 198, 92, 255), width=10)
    d2.rectangle([58, 58, s - 59, s - 59], fill=(32, 42, 74, 255), outline=(210, 158, 66, 255), width=6)
    # Glowing cyan energy channels to corners
    for cx, cy in [(90, 90), (s - 90, 90), (90, s - 90), (s - 90, s - 90)]:
        d2.line([(c, c), (cx, cy)], fill=(28, 185, 220, 220), width=14)
        d2.line([(c, c), (cx, cy)], fill=(120, 248, 255, 255), width=5)
        d2.ellipse([cx - 38, cy - 38, cx + 38, cy + 38], fill=(22, 145, 185, 255), outline=(255, 209, 102, 255), width=6)
        d2.ellipse([cx - 20, cy - 20, cx + 20, cy + 20], fill=(140, 252, 255, 255))
    # Concentric astrolabe rings
    d2.ellipse([c - 380, c - 380, c + 380, c + 380], outline=(255, 209, 102, 255), width=12)
    d2.ellipse([c - 330, c - 330, c + 330, c + 330], outline=(100, 247, 255, 230), width=7)
    d2.ellipse([c - 285, c - 285, c + 285, c + 285], outline=(218, 166, 68, 255), width=5)
    for deg in range(0, 360, 15):
        a = math.radians(deg)
        r0 = 338 if deg % 45 == 0 else 350
        d2.line([(c + r0 * math.cos(a), c + r0 * math.sin(a)),
                 (c + 372 * math.cos(a), c + 372 * math.sin(a))],
                fill=(255, 220, 128, 255), width=6 if deg % 45 == 0 else 3)
    # Big 8-point golden compass rose
    draw_star_8(d2, c, c, 325, 210, 74, (255, 209, 102, 255))
    draw_star_8(d2, c, c, 285, 170, 52, (255, 236, 170, 255))
    d2.ellipse([c - 70, c - 70, c + 70, c + 70], fill=(28, 165, 205, 255), outline=(255, 216, 118, 255), width=8)
    d2.ellipse([c - 42, c - 42, c + 42, c + 42], fill=(145, 252, 255, 255))
    d2.ellipse([c - 18, c - 18, c + 18, c + 18], fill=(255, 255, 255, 255))
    img2.save(os.path.join(DECALS_DIR, "bridge_compass_decal.png"), "PNG")

    # 3. Portal vortex swirl decal (1024x1024)
    yy, xx = np.mgrid[0:s, 0:s].astype(np.float32)
    dx = (xx - s * 0.5) / (s * 0.5)
    dy = (yy - s * 0.5) / (s * 0.5)
    r = np.sqrt(dx * dx + dy * dy)
    ang = np.arctan2(dy, dx)
    spiral = 0.5 + 0.5 * np.sin(5.0 * ang + r * 11.0)
    spiral2 = 0.5 + 0.5 * np.cos(3.0 * ang - r * 7.0)
    core = np.exp(-r * r * 5.2)
    ring = np.exp(-((r - 0.62) ** 2) * 18.0)
    # Deep violet-indigo outer -> vibrant cyan spiral -> brilliant white-cyan center
    R = np.clip(32 + 125 * spiral2 * (1 - r * 0.4) + 210 * core + 50 * spiral * ring, 0, 255)
    G = np.clip(44 + 175 * spiral * (1 - r * 0.25) + 215 * core + 130 * ring, 0, 255)
    B = np.clip(95 + 160 * np.maximum(spiral, spiral2) + 180 * core + 110 * ring, 0, 255)
    # Dark edge vignette
    edge = np.clip(1.0 - np.maximum(r - 0.78, 0.0) * 3.0, 0.25, 1.0)
    v_arr = np.stack([R * edge, G * edge, B * edge, np.full((s, s), 255)], axis=-1).astype(np.uint8)
    v_img = Image.fromarray(v_arr, mode="RGBA")
    vd = ImageDraw.Draw(v_img)
    rng2 = random.Random(303)
    for _ in range(90):
        rr = rng2.uniform(0.08, 0.85)
        aa = rng2.uniform(0, math.tau)
        sx = int(s * 0.5 + rr * s * 0.48 * math.cos(aa))
        sy = int(s * 0.5 + rr * s * 0.48 * math.sin(aa))
        sr = rng2.choice([2, 3, 4, 6])
        vd.ellipse([sx - sr, sy - sr, sx + sr, sy + sr], fill=(235, 255, 255, 240))
    v_img.save(os.path.join(DECALS_DIR, "portal_vortex_decal.png"), "PNG")

    # 4. Lumen-bot visor decal (512x512)
    vs = 512
    vi = Image.new("RGBA", (vs, vs), (18, 25, 52, 255))
    # Glow eyes
    eg = Image.new("RGBA", (vs, vs), (0, 0, 0, 0))
    egd = ImageDraw.Draw(eg)
    for ex in (176, 336):
        egd.ellipse([ex - 54, 188, ex + 54, 324], fill=(40, 215, 255, 150))
        egd.ellipse([ex - 38, 206, ex + 38, 306], fill=(100, 247, 255, 230))
    eg = eg.filter(ImageFilter.GaussianBlur(radius=14))
    vi = Image.alpha_composite(vi, eg)
    vd2 = ImageDraw.Draw(vi)
    for ex in (176, 336):
        vd2.ellipse([ex - 32, 212, ex + 32, 300], fill=(120, 250, 255, 255))
        vd2.ellipse([ex - 20, 224, ex + 20, 286], fill=(235, 255, 255, 255))
        vd2.ellipse([ex - 14, 226, ex + 2, 244], fill=(255, 255, 255, 255))
    # Subtle glass highlight arc
    vd2.arc([40, 40, vs - 40, vs - 40], start=200, end=340, fill=(130, 170, 220, 90), width=10)
    vi.save(os.path.join(DECALS_DIR, "lumen_visor_decal.png"), "PNG")

    print("Saved 4 3D decals in", DECALS_DIR)


if __name__ == "__main__":
    generate_title_banner()
    generate_summit_plaque()
    generate_decals()
