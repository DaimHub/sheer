#!/usr/bin/env python3
"""What the pictures of the docs are made with, all of it drawn here: two wallpapers and the icons of apps that do not exist.
Usage: python3 art.py folder      Needs numpy and pillow."""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

OUT = Path(sys.argv[1] if len(sys.argv) > 1 else "art")
(OUT / "icons").mkdir(parents=True, exist_ok=True)


def colour(h):
    return np.array([int(h[i : i + 2], 16) for i in (1, 3, 5)]) / 255.0


def wall(name, ground, lights, w=2560, h=1440, ribs=26, seed=3):
    """Lights behind a wall of ribbed glass."""
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    x, y = x / h, y / h
    wide = (w / h) / ribs
    at = (x / wide) % 1.0
    # A rib shows a narrow part of what is behind it, stretched to its own width.
    bent = (np.floor(x / wide) + 0.5) * wide + (at - 0.5) * wide * 3.4
    top, foot = colour(ground[0]), colour(ground[1])
    im = top + (foot - top) * y[..., None]
    for (cx, cy), r, soft, inner, outer, much in lights:
        d = np.hypot(bent - cx, y - cy)
        a = 1.0 / (1.0 + np.exp((d - r) / soft))
        t = np.clip((y - cy + r) / (2 * r), 0, 1)[..., None]
        c = colour(inner) + (colour(outer) - colour(inner)) * t
        im = im + (c - im) * (a * much)[..., None]
    # The edge of each rib catches a little light on one side and none on the other.
    im = im * (1.0 + 0.10 * (at[..., None] - 0.5)) + 0.018 * np.exp(-at * 22.0)[..., None]
    grain = np.random.default_rng(seed).normal(0, 0.006, (h, w, 1))
    Image.fromarray((np.clip(im + grain, 0, 1) * 255).astype("u1")).save(OUT / f"{name}.png")


wall("dark", ("#0b0d13", "#1a1c26"), [((0.62, 0.60), 0.34, 0.055, "#bfe3ff", "#2f6fe0", 0.95), ((1.34, 0.86), 0.26, 0.09, "#ffb38a", "#c2476f", 0.72), ((1.62, 0.12), 0.20, 0.10, "#4b5cc8", "#27306e", 0.55)])
wall("light", ("#e9edf4", "#cfd6e2"), [((1.20, 0.56), 0.36, 0.06, "#ffffff", "#7fb6ff", 0.95), ((0.42, 0.92), 0.28, 0.10, "#ffd3b8", "#f29a8f", 0.75), ((0.20, 0.10), 0.24, 0.11, "#c7d4ff", "#a9b9f2", 0.7)])

K = 1024


def tile(n, name, a, b, draw):
    """A rounded square with a sign on it."""
    y = np.mgrid[0:K, 0:K][0][..., None] / K
    ground = Image.fromarray(((colour(a) + (colour(b) - colour(a)) * y) * 255).astype("u1"))
    mask = Image.new("L", (K, K))
    ImageDraw.Draw(mask).rounded_rectangle((72, 72, K - 72, K - 72), 216, fill=255)
    im = Image.new("RGBA", (K, K))
    im.paste(ground, (0, 0), mask)
    sign = Image.new("RGBA", (K, K))
    draw(ImageDraw.Draw(sign))
    im.alpha_composite(sign)
    im.resize((256, 256), Image.LANCZOS).save(OUT / "icons" / f"{n}-{name}.png")


W, D = (255, 255, 255, 255), (20, 22, 28, 255)


def files(d):
    d.rounded_rectangle((236, 330, 560, 520), 50, fill=(255, 255, 255, 190))
    d.rounded_rectangle((236, 396, 788, 730), 62, fill=W)


def mail(d):
    d.rounded_rectangle((226, 320, 798, 704), 70, outline=W, width=54)
    d.line((262, 372, 512, 556, 762, 372), fill=W, width=54, joint="curve")


def calendar(d):
    d.rounded_rectangle((250, 262, 774, 774), 84, fill=W)
    d.rectangle((250, 400, 774, 430), fill=(226, 82, 74, 255))
    for i in range(3):
        for k in range(2):
            d.ellipse((338 + i * 134, 500 + k * 122, 402 + i * 134, 564 + k * 122), fill=(226, 82, 74, 255 if (i, k) != (2, 1) else 90))


def photos(d):
    d.ellipse((590, 270, 740, 420), fill=W)
    d.polygon([(220, 760), (440, 420), (610, 680), (690, 570), (810, 760)], fill=W)


def terminal(d):
    d.line((300, 380, 440, 512, 300, 644), fill=W, width=60, joint="curve")
    d.line((520, 650, 720, 650), fill=W, width=60)


def browser(d):
    d.ellipse((246, 246, 778, 778), outline=W, width=54)
    d.ellipse((400, 246, 624, 778), outline=W, width=46)
    d.line((250, 512, 774, 512), fill=W, width=46)


def notes(d):
    for i, w in enumerate((420, 420, 260)):
        d.rounded_rectangle((302, 350 + i * 132, 302 + w, 402 + i * 132), 26, fill=(110, 66, 6, 255))


def settings(d):
    for i, x in enumerate((640, 400, 560)):
        y = 356 + i * 156
        d.rounded_rectangle((260, y - 18, 764, y + 18), 18, fill=(255, 255, 255, 150))
        d.ellipse((x - 58, y - 58, x + 58, y + 58), fill=W)


def page(d):
    d.rounded_rectangle((320, 230, 704, 794), 60, fill=W)
    for i in range(4):
        d.rounded_rectangle((392, 350 + i * 100, 632 - (90 if i == 3 else 0), 380 + i * 100), 15, fill=(120, 128, 144, 255))


tile(1, "Files", "#6db6ff", "#2c6fe6", files)
tile(2, "Mail", "#59d0c2", "#1a8f93", mail)
tile(3, "Calendar", "#ff9d8f", "#e2524a", calendar)
tile(4, "Photos", "#b79bff", "#6d4fe0", photos)
tile(5, "Terminal", "#4a4f5c", "#1d2027", terminal)
tile(6, "Browser", "#7fd6ff", "#2a86e8", browser)
tile(7, "Notes", "#ffe08a", "#ffb23e", notes)
tile(8, "Settings", "#8b93a5", "#4e5566", settings)
tile(9, "Page", "#dfe4ee", "#b4bccb", page)


def windows(name, behind):
    """Three windows that share the screen, on this wallpaper. The one in front has the outline."""
    im = Image.open(OUT / f"{behind}.png").convert("RGBA")
    k = 4 / 3
    left, top, right, foot, gap = 12, 40, 1908, 1018, 12
    middle, across = 1130, 590
    places = [(left, top, middle, foot), (middle + gap, top, right, across), (middle + gap, across + gap, right, foot)]
    grounds = ["#17181c", "#101114", "#0c0d10"]
    photo = Image.open(OUT / "light.png").convert("RGB")
    for i, (box, ground) in enumerate(zip(places, grounds)):
        x0, y0, x1, y1 = (round(v * k) for v in box)
        w, h = x1 - x0, y1 - y0
        one = Image.new("RGBA", (w, h), tuple(int(c * 255) for c in colour(ground)) + (255,))
        d = ImageDraw.Draw(one)
        bar = lambda x, y, wide, high, c: d.rounded_rectangle((x * k, y * k, (x + wide) * k, (y + high) * k), high * k / 2, fill=c)
        for n in range(3):
            bar(w / k - 40 - n * 34, 17, 10, 10, (104, 107, 116, 255))
        bar(24, 17, (96, 70, 84)[i], 10, (200, 203, 210, 255))
        if i == 0:
            # Something to read, with a list of its chapters.
            for n, wide in enumerate((120, 96, 132, 88, 110, 74, 126)):
                bar(28, 76 + n * 34, wide, 9, (120, 124, 134, 255) if n != 2 else (235, 236, 240, 255))
            bar(260, 84, 340, 24, (240, 241, 245, 255))
            rng = np.random.default_rng(5)
            for n in range(19):
                if n % 6 != 5:
                    bar(260, 146 + n * 40, int(rng.integers(560, 780)) if n % 6 != 4 else 300, 10, (150, 154, 164, 255))
        elif i == 1:
            photo_box = (round(16 * k), round(48 * k), w - round(16 * k), h - round(16 * k))
            size = (photo_box[2] - photo_box[0], photo_box[3] - photo_box[1])
            shape = Image.new("L", size)
            ImageDraw.Draw(shape).rounded_rectangle((0, 0, *size), 14 * k, fill=255)
            one.paste(photo.crop((0, 0, 1440 * size[0] // size[1], 1440)).resize(size), photo_box[:2], shape)
        else:
            colours = [(126, 224, 138, 255), (150, 154, 164, 255), (150, 154, 164, 255), (110, 180, 255, 255), (150, 154, 164, 255), (255, 200, 110, 255), (150, 154, 164, 255), (126, 224, 138, 255)]
            for n, (wide, c) in enumerate(zip((210, 420, 360, 180, 470, 260, 390, 150), colours)):
                bar(24, 66 + n * 38, wide, 10, c)
        mask = Image.new("L", (w, h))
        ImageDraw.Draw(mask).rounded_rectangle((0, 0, w - 1, h - 1), 14 * k, fill=255)
        im.paste(one, (x0, y0), mask)
        line = Image.new("RGBA", im.size)
        own = (x0 - 3, y0 - 3, x1 + 2, y1 + 2) if i == 0 else (x0, y0, x1 - 1, y1 - 1)
        ImageDraw.Draw(line).rounded_rectangle(own, 14 * k + (3 if i == 0 else 0), outline=(240, 241, 245, 255) if i == 0 else (255, 255, 255, 34), width=4 if i == 0 else 1)
        im.alpha_composite(line)
    im.convert("RGB").save(OUT / f"{name}.png")


windows("windows", "dark")
