"""Draws every image of the Nova demo (16 pixels = 1 world unit) into `assets/` of both copies of
the game: `examples/nova` in English and `examples/nova-es` in Spanish.

    python3 examples/nova/tools/draw_art.py

Deterministic: the same code always writes the same pixels."""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pixel import (  # noqa: E402
    PAL, Canvas, blob, dither, draw_text, periodic, rng, strip, text_width,
)
from spanish import ENGLISH, SPANISH, translate  # noqa: E402


def save(name, img, img_es=None):
    """Writes the image to both games; `img_es` is the Spanish one when it has text."""
    img.save(os.path.join(ENGLISH, "assets", name), optimize=True)
    (img_es or img).save(os.path.join(SPANISH, "assets", translate(name)), optimize=True)
    print(f"{name:22} {img.width}x{img.height}")


# =======================================================================================
# The hero: Nova, a little astronaut. 6 frames of 12×16: stand, 4 walk, jump.
HERO_TOP = [
    "...kkkkk....",
    "..kwwwwwk...",
    ".kwwwwwwlk..",
    "kkwwkkkkkk..",
    "kowkCCcccdk.",
    "kowkCccccdk.",
    "kowlkcccdkk.",
    "kollkkkkkl..",
    "kokwwwwwwk..",
    "kkwwwooowlk.",
    ".kwlwwwwlwk.",
    "..kwwwwwlk..",
    "..kllllllk..",
]
LEGS = {
    "stand": ["..kwk.kwk...", "..kwk.kwk...", "..kkk.kkk..."],
    "a": [".kwk...kwk..", "kwk.....klk.", "kk.......kk."],
    "b": ["...kwklk....", "...kwklk....", "...kkkkk...."],
    "c": [".klk...kwk..", "klk.....kwk.", "kk.......kk."],
    "jump": [".kwwk.kwk...", ".kkk..kwwk..", "......kkk..."],
}
HERO_COLORS = {
    "k": "K", "w": "W", "l": "L", "o": "O", "c": "C2", "C": "C4", "d": "C1",
}


def hero_frame(legs, bob=0, arm_up=False):
    cv = Canvas(12, 16)
    top = list(HERO_TOP)
    if arm_up:
        top[9] = ".kwwwooowwk."
        top[8] = "kokwwwwwwkwk"
    cv.ascii(top, HERO_COLORS, 0, bob)
    cv.ascii(LEGS[legs], HERO_COLORS, 0, 13)
    return cv


def hero():
    frames = [
        hero_frame("stand"),
        hero_frame("a"),
        hero_frame("b", bob=1),
        hero_frame("c"),
        hero_frame("b", bob=1),
        hero_frame("jump", arm_up=True),
    ]
    save("nova.png", strip(frames))


# =======================================================================================
# Enemies
def slime():
    frames = []
    for squash in (0, 1):
        cv = Canvas(16, 12)
        rx, ry = 6.5 + squash, 4.5 - squash * 0.8
        cy = 11.5 - ry - 0.5
        blob(cv, 8, cy, rx, ry, ["M1", "M2", "M2", "M3"], bias=0.05)
        # Glossy highlight and a darker belly line.
        cv.set(5, int(cy - ry + 2), "W")
        cv.set(6, int(cy - ry + 2), "W")
        cv.set(5, int(cy - ry + 3), "W")
        for x in range(3, 14):
            if cv.get(x, 10) is not None:
                cv.set(x, 10, "M1")
        # Eyes look ahead (right).
        ey = int(cy) - (0 if squash else 1)
        for ex in (9, 12):
            cv.set(ex, ey, "W")
            cv.set(ex, ey + 1, "W")
            cv.set(ex + 1, ey + 1, "K")
            cv.set(ex + 1, ey, "W")
        cv.outline("K")
        frames.append(cv)
    save("slime.png", strip(frames))


BAT_HALVES = [
    ["k.......", "kk......", "kPk...k.", "kPPk.kdk", ".kPPkddd", ".kPPPdyd",
     "..kPPddd", "..kPkddd", "...k.kdd", "......kk", "........", "........"],
    ["........", "........", "......k.", ".....kdk", "kkk.kddd", "kPPkkdyd",
     ".kPPPddd", "..kPPddd", "...kkkdd", "......kk", "........", "........"],
    ["........", "........", "......k.", ".....kdk", "....kddd", "...kPdyd",
     "..kPPddd", ".kPPPddd", "kPPkkkdd", "kPk...kk", "kk......", "k......."],
]


def bat():
    frames = []
    for half in (BAT_HALVES[0], BAT_HALVES[1], BAT_HALVES[2], BAT_HALVES[1]):
        rows = [h + h[::-1] for h in half]
        cv = Canvas(16, 12)
        cv.ascii(rows, {"k": "K", "P": "P", "d": "D2", "y": "Y3"})
        # Fangs.
        cv.set(7, 7, "W")
        cv.set(8, 7, "W")
        frames.append(cv)
    save("bat.png", strip(frames))


# =======================================================================================
# Pick-ups
def star_shape(cv, cx, cy, r_out, r_in, sx, ramp):
    pts = []
    for i in range(10):
        a = -math.pi / 2 + i * math.pi / 5
        r = r_out if i % 2 == 0 else r_in
        pts.append((cx + math.cos(a) * r * sx, cy + math.sin(a) * r))
    for y in range(cv.h):
        for x in range(cv.w):
            px, py = x + 0.5, y + 0.5
            inside = False
            j = len(pts) - 1
            for i in range(len(pts)):
                xi, yi = pts[i]
                xj, yj = pts[j]
                if (yi > py) != (yj > py) and px < (xj - xi) * (py - yi) / (yj - yi + 1e-9) + xi:
                    inside = not inside
                j = i
            if inside:
                nx, ny = (px - cx) / (r_out * max(sx, 0.2)), (py - cy) / r_out
                light = -0.6 * nx - 0.8 * ny
                cv.set(x, y, ramp[0] if light < -0.35 else ramp[1] if light < 0.2 else ramp[2])


def star():
    frames = []
    for sx in (1.0, 0.65, 0.25, 0.65):
        cv = Canvas(12, 12)
        star_shape(cv, 6, 6.3, 5.2, 2.3, sx, ["Y1", "Y2", "Y3"])
        if sx > 0.9:
            cv.set(5, 4, "Y4")
            cv.set(4, 5, "Y4")
        cv.outline("K")
        frames.append(cv)
    save("star.png", strip(frames))


def core():
    frames = []
    for f in range(4):
        cv = Canvas(16, 16)
        # Pulsing halo (dithered).
        halo = 6.5 + (1 if f in (1, 2) else 0)
        for y in range(16):
            for x in range(16):
                d = math.hypot(x + 0.5 - 8, y + 0.5 - 8)
                if 4.5 < d < halo and dither(x, y, 0.5 if f % 2 else 0.25):
                    cv.set(x, y, "C2")
        # Crystal: a diamond with facets.
        gem = Canvas(16, 16)
        for y in range(2, 14):
            half = (y - 2) * 0.75 if y < 7 else (13 - y) * 0.6
            for x in range(16):
                if abs(x + 0.5 - 8) <= half + 0.5:
                    left = x < 8
                    top = y < 7
                    c = "C4" if (left and top) else "C3" if top else "C2" if left else "C1"
                    gem.set(x, y, c)
        gem.set(7, 4 + (f % 2), "W")
        gem.outline("K")
        cv.blit(gem, 0, 0)
        frames.append(cv)
    save("core.png", strip(frames))


HEART = [
    ".kk..kk.",
    "krrkkrrk",
    "kRrrrrrk",
    "krrrrrdk",
    ".krrrdk.",
    "..krdk..",
    "...kk...",
]


def heart():
    frames = []
    for bob in (0, 1):
        cv = Canvas(12, 12)
        cv.ascii(HEART, {"k": "K", "r": "R2", "R": "R3", "d": "R1"}, 2, 2 + bob)
        cv.set(4, 3 + bob, "W")
        frames.append(cv)
    save("heart.png", strip(frames))


# =======================================================================================
# Level pieces: tiles are drawn so they repeat seamlessly.
def dirt_fill(cv, seed, y0=0):
    r = rng(seed)
    for y in range(y0, cv.h):
        for x in range(cv.w):
            cv.set(x, y, "B3")
    for _ in range(cv.w * cv.h // 18):
        x, y = r.randrange(cv.w), r.randrange(y0, cv.h)
        cv.set(x, y, "B2")
        cv.set((x + 1) % cv.w, y, "B2")
    # Pebbles with a light top and a dark bottom.
    for _ in range(cv.w * cv.h // 90):
        x, y = r.randrange(cv.w), r.randrange(y0 + 2, cv.h - 1)
        cv.set(x, y, "B4")
        cv.set((x + 1) % cv.w, y, "B4")
        cv.set(x, y + 1, "B1")
        cv.set((x + 1) % cv.w, y + 1, "B1")
    # Roots / cracks.
    for _ in range(cv.w // 10):
        x, y = r.randrange(cv.w), r.randrange(y0 + 1, cv.h - 3)
        for i in range(3):
            cv.set((x + i // 2) % cv.w, y + i, "B1")


def grass_top():
    cv = Canvas(32, 16)
    dirt_fill(cv, 11, 0)
    r = rng(12)
    for x in range(32):
        depth = 4 + int(periodic(x, 32, [(2, 1.2, 0.3), (5, 0.8, 1.7)]) + 0.5) + r.choice((0, 0, 1))
        for y in range(depth):
            c = "G4" if y == 0 else "G3" if y < 2 else "G2" if y < depth - 1 else "G1"
            cv.set(x, y, c)
        cv.set(x, depth, "G0")
        if r.random() < 0.18:
            cv.set(x, depth + 1, "G1")
    # Highlights on the top edge.
    for x in range(0, 32, 5):
        cv.set(x + 1, 1, "G4")
    save("grass.png", cv.image())


def dirt():
    cv = Canvas(32, 32)
    dirt_fill(cv, 21)
    save("dirt.png", cv.image())


def bricks(cv, ramp, seed, row_h=8, brick_w=16, moss=False):
    """Stone bricks: ramp = (mortar, dark, base, light)."""
    r = rng(seed)
    mortar, dark, base, light = ramp
    for y in range(cv.h):
        row = y // row_h
        off = (brick_w // 2) * (row % 2)
        for x in range(cv.w):
            bx = (x + off) % brick_w
            by = y % row_h
            if by == row_h - 1 or bx == brick_w - 1:
                c = mortar
            elif by == 0 or bx == 0:
                c = light
            elif by == row_h - 2 or bx == brick_w - 2:
                c = dark
            else:
                c = base
            cv.set(x, y, c)
    for _ in range(cv.w * cv.h // 40):
        x, y = r.randrange(cv.w), r.randrange(cv.h)
        if cv.get(x, y) == PAL[base]:
            cv.set(x, y, dark)
    if moss:
        for x in range(cv.w):
            d = 2 + int(periodic(x, cv.w, [(3, 1.0, 0.5)]) + 0.5) + r.choice((0, 1))
            for y in range(d):
                cv.set(x, y, "G3" if y == 0 else "G2")
            cv.set(x, d, "G1")


def stone():
    top = Canvas(32, 16)
    bricks(top, ("S1", "S2", "S3", "S4"), 31, moss=True)
    save("stone.png", top.image())
    fill = Canvas(32, 32)
    bricks(fill, ("S0", "S1", "S2", "S3"), 32)
    save("stone_fill.png", fill.image())
    wall = Canvas(32, 32)
    bricks(wall, ("S0", "D1", "S1", "D2"), 33, row_h=8, brick_w=16)
    r = rng(34)
    for _ in range(40):
        x, y = r.randrange(32), r.randrange(32)
        wall.set(x, y, "D1")
    for x in (5, 21):  # moss running down the joints
        for y in range(r.randrange(6, 20)):
            wall.set(x + (y // 5) % 2, y, "G0" if y % 3 else "G1")
    save("wall.png", wall.image())


def stalactites():
    cv = Canvas(32, 16)
    r = rng(36)
    for x in range(32):
        cv.set(x, 0, "S1")
        cv.set(x, 1, "S1")
    x = 1
    while x < 30:
        h = r.randrange(4, 14)
        w = r.choice((2, 3))
        for y in range(2, 2 + h):
            half = w * (1 - (y - 2) / h)
            for dx in range(-w, w + 1):
                if abs(dx) <= half and 0 <= x + dx < 32:
                    cv.set(x + dx, y, "S2" if dx < 0 else "S1")
        if r.random() < 0.5:  # roots
            for y in range(2, 2 + r.randrange(6, 14)):
                cv.set(x + 2 + (y // 4) % 2, y, "G1" if y % 4 else "G2")
        x += r.randrange(4, 8)
    cv.outline("K")
    save("stalactites.png", cv.image())


def glow():
    cv = Canvas(48, 48)
    for y in range(48):
        for x in range(48):
            d = math.hypot(x + 0.5 - 24, y + 0.5 - 24) / 24
            if d < 1 and dither(x, y, (1 - d) * 0.55):
                cv.set(x, y, "Y1" if d > 0.55 else "Y2")
    save("glow.png", cv.image())


def platform(name, glow):
    cv = Canvas(16, 8)
    for x in range(16):
        cv.set(x, 0, "S4")
        cv.set(x, 1, "S3")
        for y in range(2, 6):
            cv.set(x, y, "S2" if y < 5 else "S1")
    for x in (3, 4, 11, 12):
        cv.set(x, 3, glow)
    cv.set(4, 3, "W")
    cv.set(12, 3, "W")
    # Ragged rock underside.
    for x in range(16):
        if x % 5 in (1, 2, 3):
            cv.set(x, 6, "S1")
        if x % 5 == 2:
            cv.set(x, 7, "S0")
    save(name, cv.image())


def spikes():
    cv = Canvas(16, 8)
    for i in range(2):
        cx = 4 + i * 8
        for y in range(1, 7):
            half = (y - 1) * 0.6
            for x in range(16):
                if abs(x + 0.5 - cx) <= half + 0.4:
                    cv.set(x, y, "S4" if x < cx else "S3")
        cv.set(cx - 1, 1, "W")
    for x in range(16):
        cv.set(x, 7, "S1")
    cv.outline("K")
    for x in range(16):
        cv.set(x, 7, "S1")
    save("spikes.png", cv.image())


def crate():
    cv = Canvas(16, 16)
    cv.rect(0, 0, 16, 16, "B3")
    for i in range(16):
        cv.set(i, 0, "B4")
        cv.set(0, i, "B4")
        cv.set(i, 15, "B1")
        cv.set(15, i, "B1")
        cv.set(i, i, "B2")
        cv.set(15 - i, i, "B2")
    cv.rect(1, 7, 15, 9, "B2")
    for x, y in ((2, 2), (13, 2), (2, 13), (13, 13)):
        cv.set(x, y, "S4")
    save("crate.png", cv.image())


def invisible():
    save("invisible.png", Canvas(1, 1).image())


# =======================================================================================
# Decoration
def tree(name, ramp, seed):
    cv = Canvas(48, 64)
    r = rng(seed)
    # Trunk with a highlight on the left.
    for y in range(28, 64):
        w = 3 + (1 if y > 56 else 0) + (1 if y > 60 else 0)
        for x in range(24 - w, 24 + w):
            c = "B3" if x < 24 - w + 2 else "B1" if x >= 24 + w - 2 else "B2"
            cv.set(x, y, c)
    for (x, y) in ((22, 40), (25, 48), (23, 54)):
        cv.set(x, y, "B0")
    # Branches.
    for i in range(6):
        cv.set(20 - i, 34 - i // 2, "B2")
        cv.set(28 + i, 31 - i // 2, "B2")
    # Canopy: shaded clumps, back ones darker.
    clumps = [(24, 16, 14, 11), (13, 24, 9, 7), (35, 22, 10, 8), (18, 10, 8, 7), (31, 9, 8, 7)]
    for cx, cy, rx, ry in clumps:
        blob(cv, cx, cy, rx, ry, ramp, bias=-0.05)
    for _ in range(6):
        cx, cy = r.randrange(10, 38), r.randrange(6, 26)
        blob(cv, cx, cy, 3.5, 3, ramp[1:], bias=0.1)
    # Glowing fruit.
    for _ in range(5):
        x, y = r.randrange(10, 38), r.randrange(10, 30)
        if cv.get(x, y) is not None:
            cv.set(x, y, "C3")
            cv.set(x, y + 1, "C2")
    cv.outline("K")
    save(name, cv.image())


def bush():
    cv = Canvas(32, 16)
    for cx, cy, rx, ry in ((9, 10, 8, 6), (20, 9, 9, 7), (26, 12, 6, 4)):
        blob(cv, cx, cy, rx, ry, ["G1", "G2", "G3", "G4"])
    for y in range(13, 16):
        for x in range(32):
            if cv.get(x, y) is not None:
                cv.set(x, y, "G1")
    for x, y in ((7, 6), (17, 5), (23, 8), (12, 9)):
        cv.set(x, y, "M3")
    cv.outline("K")
    for x in range(32):  # flat bottom on the ground
        if cv.get(x, 15) == PAL["K"]:
            cv.set(x, 15, None)
    save("bush.png", cv.image())


def tufts():
    cv = Canvas(16, 8)
    r = rng(51)
    for x in range(16):
        h = r.choice((2, 3, 4, 5, 3))
        for y in range(8 - h, 8):
            cv.set(x, y, "G3" if y < 8 - h + 1 else "G2")
    for x in (3, 11):
        cv.set(x, 2, "Y3")
        cv.set(x, 3, "G2")
    cv.set(7, 3, "M3")
    save("tufts.png", cv.image())


def mushroom():
    frames = []
    for glow in (0, 1):
        cv = Canvas(16, 16)
        for y in range(9, 16):
            cv.rect(7, y, 9, y + 1, "W" if y < 15 else "L")
        blob(cv, 8, 8, 6.5, 3.5, ["C1", "C2", "C3", "C4"], bias=0.1 * glow)
        cv.rect(1, 9, 15, 10, None)
        for x, y in ((5, 6), (10, 5), (8, 7)):
            cv.set(x, y, "W")
        cv.outline("K")
        if glow:
            for x, y in ((2, 3), (14, 4), (12, 1), (4, 1)):
                cv.set(x, y, "C3")
        frames.append(cv)
    save("mushroom.png", strip(frames))


def rock():
    cv = Canvas(24, 16)
    blob(cv, 12, 12, 11, 8, ["S1", "S2", "S3", "S4"])
    cv.rect(0, 15, 24, 16, None)
    for x in range(24):
        if cv.get(x, 14) is not None:
            cv.set(x, 14, "S1")
    cv.set(8, 9, "S1")
    cv.set(9, 10, "S1")
    cv.set(15, 8, "G3")
    cv.set(16, 8, "G3")
    cv.outline("K")
    for x in range(24):
        if cv.get(x, 15) == PAL["K"]:
            cv.set(x, 15, None)
    save("rock.png", cv.image())


def crystals():
    cv = Canvas(16, 16)
    for cx, h, w, ramp in ((5, 9, 2, ("M1", "M2", "M3")), (9, 13, 3, ("C1", "C2", "C3")),
                           (13, 7, 2, ("M1", "M2", "M3"))):
        for y in range(16 - h, 16):
            t = (y - (16 - h)) / h
            half = w * min(1.0, t * 2.5)
            for x in range(16):
                if abs(x + 0.5 - cx) <= half:
                    cv.set(x, y, ramp[2] if x < cx - 0.5 else ramp[1] if x < cx + 0.5 else ramp[0])
    cv.set(8, 6, "W")
    cv.outline("K")
    for x in range(16):
        if cv.get(x, 15) == PAL["K"]:
            cv.set(x, 15, None)
    save("crystals.png", cv.image())


def torch():
    frames = []
    flames = [
        ["..y..", ".yoy.", ".ooo.", "..o.."],
        [".y...", ".yy..", ".ooy.", "..o.."],
        ["...y.", "..yy.", ".yoo.", "..o.."],
        ["..y..", ".yyy.", ".oyo.", "..o.."],
    ]
    for fl in flames:
        cv = Canvas(8, 16)
        cv.rect(3, 7, 5, 16, "B2")
        cv.set(3, 7, "B4")
        cv.rect(2, 6, 6, 7, "S3")
        cv.ascii(fl, {"y": "Y3", "o": "O"}, 1, 2)
        cv.outline("K")
        # Warm glow.
        for y in range(0, 9):
            for x in range(8):
                if cv.get(x, y) is None and math.hypot(x - 3.5, y - 4) < 4 and dither(x, y, 0.25):
                    cv.set(x, y, "Y2")
        frames.append(cv)
    save("torch.png", strip(frames))


SIGN_ICONS = {
    "sign_arrow.png": (["...#..", "...##.", "######", "######", "...##.", "...#.."], "W"),
    "sign_jump.png": (["..##..", ".####.", "######", "..##..", "..##..", "..##.."], "Y3"),
    "sign_core.png": (["..#...", ".###..", "#####.", ".###..", "..#...", "......"], "C3"),
}


def signs():
    for name, (icon, color) in SIGN_ICONS.items():
        cv = Canvas(16, 16)
        cv.rect(7, 10, 9, 16, "B2")
        cv.set(7, 10, "B3")
        cv.rect(1, 1, 15, 10, "B3")
        for x in range(1, 15):
            cv.set(x, 1, "B4")
            cv.set(x, 9, "B1")
            cv.set(x, 5, "B2")
        cv.ascii(icon, {"#": color}, 5 if name != "sign_core.png" else 5, 2)
        if name == "sign_core.png":
            cv.ascii(["#", "#", "#"], {"#": "W"}, 11, 3)
        cv.outline("K")
        save(name, cv.image())


def beacon():
    def base(cv):
        cv.rect(7, 8, 9, 30, "S3")
        for y in range(8, 30):
            cv.set(7, y, "S4")
        cv.rect(4, 29, 12, 32, "S2")
        cv.rect(4, 29, 12, 30, "S4")
        cv.rect(5, 6, 11, 9, "S2")

    off = Canvas(16, 32)
    base(off)
    blob(off, 8, 4, 3.5, 3.5, ["S1", "S2", "S3"])
    off.outline("K")
    save("beacon.png", off.image())

    frames = []
    for f in range(4):
        cv = Canvas(16, 32)
        base(cv)
        blob(cv, 8, 4, 3.5, 3.5, ["G2", "G3", "G4", "Y4"])
        # Flag waving.
        for y in range(10, 16):
            for x in range(9, 15):
                wave = int(math.sin((x - 9) * 1.1 + f * 1.57) * 1.2)
                cv.set(x, y + wave, "G3" if y < 13 else "G2")
        cv.outline("K")
        for y in range(16):
            for x in range(16):
                if cv.get(x, y) is None and math.hypot(x - 7.5, y - 4) < 7 and dither(x, y, 0.2 + 0.1 * (f % 2)):
                    cv.set(x, y, "G4")
        frames.append(cv)
    save("beacon_on.png", strip(frames))


def portal():
    def arch(cv):
        for y in range(48):
            for x in range(32):
                dx, dy = (x + 0.5 - 16) / 15, (y + 0.5 - 22) / 21
                d = dx * dx + dy * dy
                if y < 44 and 0.62 < d <= 1.0:
                    cv.set(x, y, "S3" if dx < 0 else "S2")
                    if 0.62 < d < 0.7:
                        cv.set(x, y, "S4" if dx < 0 else "S3")
        cv.rect(2, 42, 30, 48, "S2")
        cv.rect(2, 42, 30, 43, "S4")
        for x in range(4, 29, 6):
            cv.set(x, 45, "S1")
        # Rune stones on the arch.
        for a in range(5):
            ang = math.pi * (0.15 + 0.175 * a)
            x = 16 - math.cos(ang) * 13.5
            y = 22 - math.sin(ang) * 19
            cv.set(x, y, "D2")

    off = Canvas(32, 48)
    arch(off)
    for y in range(48):
        for x in range(32):
            dx, dy = (x + 0.5 - 16) / 15, (y + 0.5 - 22) / 21
            if dx * dx + dy * dy <= 0.62 and y < 42:
                off.set(x, y, "S0" if dither(x, y, 0.5) else "D1")
    off.outline("K")
    save("portal.png", off.image())

    frames = []
    for f in range(4):
        cv = Canvas(32, 48)
        arch(cv)
        for y in range(48):
            for x in range(32):
                dx, dy = (x + 0.5 - 16) / 15, (y + 0.5 - 22) / 21
                d = dx * dx + dy * dy
                if d <= 0.62 and y < 42:
                    ang = math.atan2(dy, dx)
                    swirl = math.sin(ang * 3 + d * 9 - f * math.pi / 2)
                    c = "C4" if d < 0.06 else "C3" if swirl > 0.55 else "M2" if swirl < -0.4 else "C2"
                    if swirl < -0.75:
                        c = "M3"
                    cv.set(x, y, c)
        for ax, ay in ((8, 14), (24, 18), (12, 30), (20, 10)):
            if (ax + ay + f) % 3 == 0:
                cv.set(ax, ay, "W")
        # Lit runes.
        for a in range(5):
            ang = math.pi * (0.15 + 0.175 * a)
            cv.set(16 - math.cos(ang) * 13.5, 22 - math.sin(ang) * 19, "C3")
        cv.outline("K")
        frames.append(cv)
    save("portal_on.png", strip(frames))


def ship_hull(cv, cx, cy, ang, length, radius):
    """A rounded hull (capsule) rotated by `ang` radians."""
    ca, sa = math.cos(ang), math.sin(ang)
    for y in range(cv.h):
        for x in range(cv.w):
            px, py = x + 0.5 - cx, y + 0.5 - cy
            u = px * ca + py * sa
            v = -px * sa + py * ca
            # Nose tapers to the right.
            r = radius * (1.0 - max(0.0, u / (length / 2)) ** 2 * 0.65)
            if abs(u) <= length / 2 and abs(v) <= r:
                ny = v / max(r, 1e-3)
                c = "W" if ny < -0.35 else "L" if ny < 0.45 else "P"
                if abs(u + length * 0.18) < 1.2:
                    c = "O"
                cv.set(x, y, c)
    return ca, sa


def crashed_ship():
    frames = []
    for f in range(2):
        cv = Canvas(64, 40)
        ang = -0.32
        ca, sa = ship_hull(cv, 30, 24, ang, 46, 9)
        # Window.
        wx, wy = 30 + ca * 10, 24 + sa * 10 - 2
        blob(cv, wx, wy, 3.6, 3.6, ["C1", "C2", "C3", "C4"])
        # Cracks and dents.
        for (x, y) in ((26, 27), (27, 28), (28, 28), (36, 22), (37, 23)):
            cv.set(x, y, "D2")
        # Debris and dirt pile at the bottom.
        for x in range(4, 60):
            h = 3 + int(periodic(x, 56, [(3, 1.3, 0.2), (7, 0.6, 1.1)]))
            for y in range(40 - h, 40):
                cv.set(x, y, "B2" if y > 40 - h else "B3")
        cv.outline("K")
        # Smoke puffs from the engine (animated).
        for i, (sx, sy) in enumerate(((8, 12), (6, 7), (9, 3))):
            r = 2.2 + ((i + f) % 2) * 0.8
            blob(cv, sx + f, sy, r, r, ["P", "L", "SK5"])
        frames.append(cv)
    save("crashed_ship.png", strip(frames))


def rocket():
    frames = []
    for f in range(4):
        cv = Canvas(32, 64)
        for y in range(4, 50):
            t = (y - 4) / 46
            half = 9 * math.sqrt(min(1.0, t * 3.2)) if t < 0.32 else 9
            for x in range(32):
                dx = x + 0.5 - 16
                if abs(dx) <= half:
                    n = dx / max(half, 1e-3)
                    c = "W" if n < -0.3 else "L" if n < 0.5 else "P"
                    if 36 <= y <= 38:
                        c = "O"
                    cv.set(x, y, c)
        blob(cv, 16, 24, 4.5, 4.5, ["C1", "C2", "C3", "C4"])
        # Fins and nozzle.
        for i in range(12):
            for j in range(i // 2 + 2):
                cv.set(7 - j, 40 + i, "O" if j < 3 else "Y1")
                cv.set(24 + j, 40 + i, "Y1" if j < 3 else "O")
        cv.rect(11, 50, 21, 54, "S3")
        cv.rect(11, 50, 21, 51, "S4")
        cv.outline("K")
        # Engine glow, idling.
        for y in range(54, 64):
            for x in range(32):
                d = abs(x + 0.5 - 16) / 5 + (y - 54) / (6 + f % 2 * 3)
                if d < 1.0:
                    cv.set(x, y, "Y4" if d < 0.4 else "Y3" if d < 0.7 else "O")
        frames.append(cv)
    save("rocket.png", strip(frames))


# =======================================================================================
# Backgrounds (parallax layers, 16 px per unit)
def sky():
    w, h = 576, 320
    cv = Canvas(w, h)
    bands = ["SK0", "SK1", "SK2", "SK3", "SK4", "SK5", "SK6"]
    for y in range(h):
        t = y / (h - 1) * (len(bands) - 1)
        i = int(t)
        frac = t - i
        for x in range(w):
            c = bands[min(i + 1, len(bands) - 1)] if dither(x, y, frac) else bands[i]
            cv.set(x, y, c)
    r = rng(71)
    for _ in range(260):
        x, y = r.randrange(w), r.randrange(int(h * 0.55))
        c = r.choice(["W", "W", "SK5", "C3", "Y4"])
        cv.set(x, y, c)
        if r.random() < 0.08:
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                cv.set(x + dx, y + dy, "SK4")
    # A ringed planet: the "orbit" of Orbit Engine.
    px, py, pr = 400, 112, 34
    for y in range(py - pr - 2, py + pr + 2):
        for x in range(px - pr - 2, px + pr + 2):
            dx, dy = (x + 0.5 - px) / pr, (y + 0.5 - py) / pr
            d = dx * dx + dy * dy
            if d <= 1.0:
                light = -0.7 * dx - 0.5 * dy + (1 - d) * 0.4
                band = int((dy + 1) * 5) % 3
                ramp = [["M1", "M2", "M3"], ["D2", "P", "L"], ["M1", "P", "M3"]][band]
                c = ramp[0] if light < -0.1 else ramp[1] if light < 0.45 else ramp[2]
                if dither(x, y, max(0.0, -light - 0.2)):
                    c = "D1"
                cv.set(x, y, c)
    # The ring: tilted ellipse; its back half hides behind the planet.
    tilt = -0.28
    ct, st = math.cos(tilt), math.sin(tilt)
    for y in range(py - 30, py + 30):
        for x in range(px - 75, px + 75):
            dx, dy = x + 0.5 - px, y + 0.5 - py
            u = dx * ct + dy * st
            v = -dx * st + dy * ct
            rr = (u / 64) ** 2 + (v / 12) ** 2
            if not 0.68 < rr <= 1.0:
                continue
            behind = v < 0 and dx * dx + dy * dy < pr * pr
            if behind:
                continue
            cv.set(x, y, "Y4" if rr < 0.78 else "SK6" if rr < 0.9 else "L")
    save("sky.png", cv.image())


def clouds():
    cv = Canvas(256, 64)
    r = rng(81)
    for i in range(6):
        cx = 20 + i * 42 + r.randrange(-6, 6)
        cy = 26 + r.randrange(-10, 14)
        for j in range(4):
            blob(cv, cx + j * 7 - 10, cy - (j % 2) * 4, 9 + r.random() * 4, 6 + r.random() * 2,
                 ["SK4", "SK5", "W"], wrap=True)
        for x in range(cx - 22, cx + 22):
            for y in range(cy + 3, cy + 10):
                cv.set(x % 256, y, None)
    save("clouds.png", cv.image())


def ridge_layer(name, seed, base, amp, terms, fill, rim, detail=None):
    w, h = 256, 160
    cv = Canvas(w, h)
    r = rng(seed)
    for x in range(w):
        top = int(base - periodic(x, w, terms) * amp)
        for y in range(max(0, top), h):
            c = fill[0]
            if y == top:
                c = rim
            elif y - top < len(fill) * 6:
                c = fill[min(len(fill) - 1, (y - top) // 6)]
            else:
                c = fill[-1]
            cv.set(x, y, c)
        if detail:
            detail(cv, x, top, r)
    save(name, cv.image())


def snow(cv, x, top, r):
    if top < 46:
        for y in range(top, min(top + 3 + (46 - top) // 6, 160)):
            cv.set(x, y, "L" if y > top else "W")


def far_trees(cv, x, top, r):
    pass


def mountains():
    ridge_layer(
        "mountains.png", 91, 58, 26,
        [(1, 0.5, 0.0), (2, 0.6, 1.3), (5, 0.35, 0.4), (9, 0.18, 2.0), (17, 0.08, 0.7)],
        ["D2", "D2", "D1"], "P", snow,
    )


def hills():
    w, h = 256, 160
    cv = Canvas(w, h)
    for x in range(w):
        top = int(70 - periodic(x, w, [(2, 0.6, 0.5), (3, 0.5, 2.0), (7, 0.2, 1.0)]) * 16)
        for y in range(top, h):
            c = "SK1" if y > top + 1 else "SK2"
            cv.set(x, y, c)
    # Rounded tree silhouettes along the ridge.
    r = rng(101)
    x = 0
    while x < w:
        top = int(70 - periodic(x, w, [(2, 0.6, 0.5), (3, 0.5, 2.0), (7, 0.2, 1.0)]) * 16)
        rr = r.randrange(5, 10)
        blob(cv, x, top - rr // 2, rr * 0.8, rr, ["SK1", "SK1", "SK2"], wrap=True)
        for y in range(top - rr // 2, top + 4):
            cv.set(x % w, y, "SK1")
        x += r.randrange(7, 15)
    save("hills.png", cv.image())


def forest():
    w, h = 256, 160
    cv = Canvas(w, h)
    for x in range(w):
        top = int(92 - periodic(x, w, [(3, 0.5, 0.2), (4, 0.4, 1.4)]) * 8)
        for y in range(top, h):
            cv.set(x, y, "G0")
    r = rng(111)
    x = 4
    while x < w:
        top = int(92 - periodic(x, w, [(3, 0.5, 0.2), (4, 0.4, 1.4)]) * 8)
        height = r.randrange(26, 52)
        trunk = r.choice((1, 2))
        for y in range(top - height // 2, top + 2):
            for dx in range(trunk):
                cv.set((x + dx) % w, y, "B0")
        # Layered pine-like canopy.
        for k in range(4):
            cy = top - height + k * (height // 5)
            half = 3 + k * 2
            for y in range(cy, cy + height // 4):
                hw = int(half * (y - cy) / max(1, height // 4)) + 1
                for dx in range(-hw, hw + 1):
                    c = "G1" if dx < -hw // 2 and k < 3 else "G0"
                    cv.set((x + dx) % w, y, c)
        x += r.randrange(12, 24)
    # Glowing spores.
    for _ in range(40):
        sx, sy = r.randrange(w), r.randrange(60, 140)
        if cv.get(sx, sy) is not None:
            cv.set(sx, sy, "C2")
    save("forest.png", cv.image())


# =======================================================================================
# Title and end banners
def logo(sub):
    cv = Canvas(176, 72)
    text = "NOVA"
    scale = 5
    tw = text_width(text, scale, gap=1)
    x0 = (176 - tw) // 2
    shadow = Canvas(176, 72)
    draw_text(shadow, text, x0 + 2, 6, "D1", scale)
    shadow.outline("D1")
    cv.blit(shadow, 0, 0)
    logo = Canvas(176, 72)
    draw_text(logo, text, x0, 4, "Y3", scale, gradient=["Y4", "Y3", "Y3", "Y2", "O", "Y1"])
    logo.outline("K")
    logo.outline("K")
    cv.blit(logo, 0, 0)
    # Shine.
    for i in range(6):
        cv.set(x0 + 2 + i, 6, "W")
    sw = text_width(sub)
    line = Canvas(176, 72)
    draw_text(line, sub, (176 - sw) // 2, 50, "C3")
    line.outline("K")
    cv.blit(line, 0, 0)
    return cv.image()


def board(lines, w, h):
    cv = Canvas(w, h)
    cv.rect(1, 1, w - 1, h - 1, "D1")
    for x in range(1, w - 1):
        cv.set(x, 1, "P")
        cv.set(x, h - 2, "K")
    for y in range(1, h - 1):
        cv.set(1, y, "P")
    y = (h - len(lines) * 10 + 2) // 2
    for text, color in lines:
        draw_text(cv, text, (w - text_width(text)) // 2, y, color)
        y += 10
    cv.outline("K")
    return cv.image()


def victory(text, s, s2):
    cv = Canvas(240, 64)
    tw = text_width(text, 2)
    logo = Canvas(240, 64)
    draw_text(logo, text, (240 - tw) // 2, 8, "Y3", 2, gradient=["Y4", "Y3", "Y2", "O"])
    logo.outline("K")
    logo.outline("K")
    cv.blit(logo, 0, 0)
    sub = Canvas(240, 64)
    draw_text(sub, s, (240 - text_width(s)) // 2, 36, "C3")
    draw_text(sub, s2, (240 - text_width(s2)) // 2, 48, "W")
    sub.outline("K")
    cv.blit(sub, 0, 0)
    return cv.image()


def banners():
    save("logo.png", logo("AN ORBIT ENGINE DEMO"), logo("UNA DEMO DE ORBIT ENGINE"))
    save("controls.png",
         board([("← →  MOVE", "W"), ("SPACE  JUMP", "Y3")], 96, 32),
         board([("← →  MOVER", "W"), ("ESPACIO  SALTAR", "Y3")], 96, 32))
    save("objective.png",
         board([("RECOVER THE 3 CORES", "C3"), ("AND REACH THE PORTAL", "W")], 144, 32),
         board([("RECUPERA LOS 3 NÚCLEOS", "C3"), ("Y LLEGA AL PORTAL", "W")], 144, 32))
    save("portal_closed.png",
         board([("THE PORTAL NEEDS", "W"), ("3 CORES", "C3")], 112, 32),
         board([("EL PORTAL NECESITA", "W"), ("3 NÚCLEOS", "C3")], 112, 32))
    save("victory.png",
         victory("MISSION COMPLETE!", "MADE WITH ORBIT ENGINE", "THANKS FOR PLAYING"),
         victory("¡MISIÓN CUMPLIDA!", "HECHO CON ORBIT ENGINE", "GRACIAS POR JUGAR"))


def main():
    for game in (ENGLISH, SPANISH):
        os.makedirs(os.path.join(game, "assets"), exist_ok=True)
    hero()
    slime()
    bat()
    star()
    core()
    heart()
    grass_top()
    dirt()
    stone()
    stalactites()
    glow()
    platform("platform.png", "C3")
    platform("moving_platform.png", "Y3")
    spikes()
    crate()
    invisible()
    tree("tree.png", ["G0", "G1", "G2", "G3", "G4"], 41)
    tree("pink_tree.png", ["M1", "M1", "M2", "M3", "W"], 42)
    bush()
    tufts()
    mushroom()
    rock()
    crystals()
    torch()
    signs()
    beacon()
    portal()
    crashed_ship()
    rocket()
    sky()
    clouds()
    mountains()
    hills()
    forest()
    banners()


if __name__ == "__main__":
    main()
