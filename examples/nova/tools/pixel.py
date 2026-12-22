"""Tiny pixel-art toolkit for the Nova demo: a palette, a canvas with automatic outlines,
shaded shapes and a 5×7 pixel font. Only needs Pillow to write the PNG files."""

import math
import random

from PIL import Image


def hexc(h):
    h = h.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), 255)


# One palette for the whole game so every image matches.
PAL = {
    "K": "#140f1f",  # outline
    "D1": "#251c38", "D2": "#3c2f5c", "P": "#5f4f8f", "L": "#9d92cf", "W": "#f3f0ff",
    "SK0": "#0f1430", "SK1": "#18244f", "SK2": "#26407a", "SK3": "#3d65a8", "SK4": "#6f99cf",
    "SK5": "#b9b8de", "SK6": "#f0bfa8",
    "G0": "#123524", "G1": "#1d5231", "G2": "#2b7a3f", "G3": "#4fae4c", "G4": "#9be05a",
    "B0": "#2a1812", "B1": "#432719", "B2": "#633b25", "B3": "#8a5633", "B4": "#b67b4a",
    "S0": "#1b1b29", "S1": "#2a2b3d", "S2": "#43465e", "S3": "#666c8a", "S4": "#9aa2c0",
    "Y1": "#a8561a", "Y2": "#e8952e", "Y3": "#ffd75e", "Y4": "#fff4bf",
    "R1": "#6e1a2d", "R2": "#c9344d", "R3": "#ff6b7d",
    "C1": "#145f7d", "C2": "#22a6c8", "C3": "#7eeaff", "C4": "#d9fbff",
    "M1": "#5a1f6e", "M2": "#9b3fb3", "M3": "#e07fe8",
    "O": "#ff8a3d",
}
PAL = {k: hexc(v) for k, v in PAL.items()}


class Canvas:
    def __init__(self, w, h):
        self.w, self.h = w, h
        self.px = [[None] * w for _ in range(h)]

    def set(self, x, y, c):
        x, y = int(x), int(y)
        if 0 <= x < self.w and 0 <= y < self.h:
            self.px[y][x] = PAL[c] if isinstance(c, str) else c

    def get(self, x, y):
        if 0 <= x < self.w and 0 <= y < self.h:
            return self.px[y][x]
        return None

    def fill(self, c):
        for y in range(self.h):
            for x in range(self.w):
                self.set(x, y, c)

    def rect(self, x0, y0, x1, y1, c):
        for y in range(int(y0), int(y1)):
            for x in range(int(x0), int(x1)):
                self.set(x, y, c)

    def ascii(self, rows, cmap, ox=0, oy=0):
        for y, row in enumerate(rows):
            for x, ch in enumerate(row):
                if ch in cmap:
                    self.set(ox + x, oy + y, cmap[ch])

    def outline(self, c="K", diagonal=False):
        """Adds an outline around every drawn pixel (on the empty side)."""
        col = PAL[c] if isinstance(c, str) else c
        n = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        if diagonal:
            n += [(1, 1), (1, -1), (-1, 1), (-1, -1)]
        add = []
        for y in range(self.h):
            for x in range(self.w):
                if self.px[y][x] is None and any(
                    self.get(x + dx, y + dy) is not None for dx, dy in n
                ):
                    add.append((x, y))
        for x, y in add:
            self.px[y][x] = col

    def blit(self, other, ox, oy):
        for y in range(other.h):
            for x in range(other.w):
                if other.px[y][x] is not None:
                    self.set(ox + x, oy + y, other.px[y][x])

    def flip_x(self):
        out = Canvas(self.w, self.h)
        for y in range(self.h):
            out.px[y] = list(reversed(self.px[y]))
        return out

    def image(self):
        img = Image.new("RGBA", (self.w, self.h), (0, 0, 0, 0))
        for y in range(self.h):
            for x in range(self.w):
                if self.px[y][x] is not None:
                    img.putpixel((x, y), self.px[y][x])
        return img


def strip(frames):
    w, h = frames[0].w, frames[0].h
    img = Image.new("RGBA", (w * len(frames), h), (0, 0, 0, 0))
    for i, f in enumerate(frames):
        img.paste(f.image(), (i * w, 0))
    return img


def shade(ramp, nx, ny, bias=0.0):
    """Picks a colour of `ramp` (dark → light) from a surface direction (light from top-left)."""
    light = (-0.55 * nx - 0.83 * ny) * 0.5 + 0.5 + bias
    i = max(0, min(len(ramp) - 1, int(light * len(ramp))))
    return ramp[i]


def blob(cv, cx, cy, rx, ry, ramp, bias=0.0, wrap=False):
    """A shaded ellipse."""
    for y in range(int(cy - ry - 1), int(cy + ry + 2)):
        for x in range(int(cx - rx - 1), int(cx + rx + 2)):
            dx, dy = (x + 0.5 - cx) / rx, (y + 0.5 - cy) / ry
            d = dx * dx + dy * dy
            if d <= 1.0:
                xx = x % cv.w if wrap else x
                cv.set(xx, y, shade(ramp, dx, dy, bias))


BAYER = [[0, 2], [3, 1]]


def dither(x, y, t):
    """True on a 2×2 ordered pattern with density `t` (0..1)."""
    return (BAYER[y % 2][x % 2] + 0.5) / 4.0 < t


# ---------------------------------------------------------------------------------------
# 5×7 pixel font
FONT = {
    "A": [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "B": ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
    "C": [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
    "D": ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
    "E": ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
    "F": ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
    "G": [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".####"],
    "H": ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "I": ["###", ".#.", ".#.", ".#.", ".#.", ".#.", "###"],
    "J": ["..###", "...#.", "...#.", "...#.", "#..#.", "#..#.", ".##.."],
    "K": ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
    "L": ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
    "M": ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
    "N": ["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#"],
    "O": [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "P": ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
    "Q": [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
    "R": ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
    "S": [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
    "T": ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
    "U": ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "V": ["#...#", "#...#", "#...#", "#...#", ".#.#.", ".#.#.", "..#.."],
    "W": ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#"],
    "X": ["#...#", ".#.#.", ".#.#.", "..#..", ".#.#.", ".#.#.", "#...#"],
    "Y": ["#...#", ".#.#.", "..#..", "..#..", "..#..", "..#..", "..#.."],
    "Z": ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"],
    "Ó": ["..#..", ".###.", "#...#", "#...#", "#...#", "#...#", ".###."],
    "Ú": ["..#..", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "Í": [".#.", "###", ".#.", ".#.", ".#.", ".#.", "###"],
    "É": ["..#..", "#####", "#....", "####.", "#....", "#....", "#####"],
    "Á": ["..#..", ".###.", "#...#", "#####", "#...#", "#...#", "#...#"],
    "Ñ": [".####", "#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#"],
    "!": ["#", "#", "#", "#", "#", ".", "#"],
    "¡": ["#", ".", "#", "#", "#", "#", "#"],
    ".": [".", ".", ".", ".", ".", ".", "#"],
    ":": [".", ".", "#", ".", ".", "#", "."],
    "·": [".", ".", ".", "#", ".", ".", "."],
    "-": ["...", "...", "...", "###", "...", "...", "..."],
    "/": ["....#", "....#", "...#.", "..#..", ".#...", "#....", "#...."],
    "0": [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."],
    "1": [".#.", "##.", ".#.", ".#.", ".#.", ".#.", "###"],
    "2": [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"],
    "3": ["####.", "....#", "....#", ".###.", "....#", "....#", "####."],
    "←": [".......", "..#....", ".##....", "#######", ".##....", "..#....", "......."],
    "→": [".......", "....#..", "....##.", "#######", "....##.", "....#..", "......."],
    " ": ["...", "...", "...", "...", "...", "...", "..."],
}


def text_width(text, scale=1, gap=1):
    return sum((len(FONT[ch][0]) + gap) * scale for ch in text) - gap * scale


def draw_text(cv, text, x, y, color, scale=1, gap=1, gradient=None):
    """Draws `text` with its top-left at (x, y). `gradient` = colours from top to bottom."""
    for ch in text:
        glyph = FONT[ch]
        for gy, row in enumerate(glyph):
            for gx, bit in enumerate(row):
                if bit != "#":
                    continue
                for sy in range(scale):
                    for sx in range(scale):
                        c = color
                        if gradient:
                            t = (gy * scale + sy) / (7 * scale)
                            c = gradient[min(len(gradient) - 1, int(t * len(gradient)))]
                        cv.set(x + gx * scale + sx, y + gy * scale + sy, c)
        x += (len(glyph[0]) + gap) * scale


def rng(seed):
    return random.Random(seed)


def periodic(x, period, terms):
    """A seamless 1D curve: sum of sines whose periods divide `period`. terms = [(k, amp, phase)]."""
    return sum(a * math.sin(2 * math.pi * k * x / period + p) for k, a, p in terms)
