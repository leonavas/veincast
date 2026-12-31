#!/usr/bin/env python3
"""uv run --no-project --with numpy,scipy,pillow,fonttools python docs/video/generate.py [veins|fonts|sound]

Writes the vein maps, the fonts and the mark to media/, the wordmark outlines to src/letters.rs, and all the sound to audio/. The music is pure synthesis.
"""

import math
import random
import re
import shutil
import sys
from pathlib import Path

import numpy as np
from fontTools import subset, ttLib
from PIL import Image, ImageDraw
from scipy import ndimage, signal
from scipy.io import wavfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
OUT = HERE / "media"
AUDIO = HERE / "audio"
SR = 48000
BEAT = 0.5
END = 50.0

W, H, SS = 1920, 1080, 2
GROW = 14


class Veins:
    """Red: distance to the edge of the vein. Green: distance from the origin along the vein. Blue: the halo of the halftone."""

    def __init__(self, seed):
        self.r = random.Random(seed)
        self.mask = Image.new("L", (W * SS, H * SS), 0)
        self.grow = Image.new("F", (W * SS, H * SS), 0)
        self.m, self.g = ImageDraw.Draw(self.mask), ImageDraw.Draw(self.grow)
        self.clear = []

    def seg(self, a, b, w, grow):
        a, b, w = [v * SS for v in a], [v * SS for v in b], max(w, 1.0) * SS
        for d, v in ((self.m, 255), (self.g, float(grow))):
            d.line([*a, *b], fill=v, width=max(1, round(w)))
            if w > 2.5:
                d.ellipse([b[0] - w / 2, b[1] - w / 2, b[0] + w / 2, b[1] + w / 2], fill=v)

    def vein(self, x, y, a, w, n, depth, grow):
        drift = 0
        for i in range(int(n)):
            drift = drift * 0.86 + (self.r.random() - 0.5) * 0.17
            a += drift
            t = w * (1 - i / n * 0.85)
            nx, ny = x + math.cos(a) * 7, y + math.sin(a) * 7
            grow += 7
            self.seg((x, y), (nx, ny), t, grow)
            x, y = nx, ny
            if depth and i > 3 and self.r.random() < 0.085:
                side = self.r.choice((-1, 1)) * (0.45 + self.r.random() * 0.5)
                self.vein(x, y, a + side, t * 0.62, n * (0.3 + self.r.random() * 0.3), depth - 1, grow)

    def trunk(self, p, w0, w1, grow=0, twigs=0.13, reach=(24, 28), wave=2.2, steps=200, length=None):
        at = lambda t: [(1 - t) ** 3 * p[0][k] + 3 * (1 - t) ** 2 * t * p[1][k] + 3 * (1 - t) * t * t * p[2][k] + t**3 * p[3][k] for k in (0, 1)]
        last = at(0)
        for i in range(1, steps + 1):
            q = at(i / steps)
            a = math.atan2(q[1] - last[1], q[0] - last[0])
            w = w0 + (w1 - w0) * i / steps
            q[1] += math.sin(i / 7) * wave
            grow += length / steps if length else math.dist(q, last)
            self.seg(last, q, w, grow)
            if i > 10 and self.r.random() < twigs:
                side = self.r.choice((-1, 1)) * (0.4 + self.r.random() * 0.5)
                self.vein(*q, a + side, w * 0.55, reach[0] + self.r.random() * reach[1], 3, grow)
            last = q
        return grow

    def save(self, name):
        mask = np.asarray(self.mask) > 127
        inside = ndimage.distance_transform_edt(mask)
        outside, (iy, ix) = ndimage.distance_transform_edt(~mask, return_indices=True)
        shrink = lambda a: a.reshape(H, SS, W, SS).mean((1, 3))
        sdf = shrink(np.clip(inside - outside, -32, 32)) / SS
        grow = np.asarray(self.grow)[iy, ix][::SS, ::SS]
        zone = np.zeros((H, W))
        for x, y, w, h in self.clear:
            zone[max(0, y) : y + h, max(0, x) : x + w] = 1
        zone = np.clip(ndimage.gaussian_filter(zone, 26), 0, 1)
        sdf -= zone * 22
        core = np.clip(sdf + 0.5, 0, 1)
        halo = np.zeros((H, W))
        for s, o in ((52, 1), (20, 0.9), (7.5, 0.8)):
            halo += ndimage.gaussian_filter(core, s) * o
        rgb = np.stack([sdf * 8 + 128, grow / GROW, halo * 255], 2)
        Image.fromarray(np.clip(rgb.round(), 0, 255).astype(np.uint8), "RGB").save(OUT / f"{name}.png", optimize=True)
        print(name, "longest", int(grow.max()))


def veins():
    v = Veins(11)
    v.trunk([(470, 640), (640, 780), (800, 520), (1040, 620)], 24, 20, twigs=0.10, wave=1.2)
    v.trunk([(430, 860), (700, 1060), (1100, 960), (1500, 1010)], 13, 6)
    v.trunk([(430, 320), (560, 60), (1000, 40), (1960, 60)], 13, 5, twigs=0.16)
    v.trunk([(250, 420), (150, 300), (90, 240), (-30, 230)], 13, 7, steps=70, twigs=0.2)
    v.trunk([(250, 820), (160, 900), (80, 860), (-30, 940)], 12, 6, steps=70, twigs=0.2)
    v.trunk([(1500, 1010), (1700, 1010), (1800, 900), (1950, 860)], 7, 4, grow=1150, steps=90)
    v.clear = [(610, 130, 1130, 260)]
    v.save("conn")

    v = Veins(5)
    for y in (430, 730):
        v.trunk([(170, y), (500, y - 16), (900, y + 16), (1330, y)], 15, 13, twigs=0.16, reach=(9, 13), length=1160, wave=1.6)
    v.clear = [(1380, 330, 420, 520), (120, 180, 420, 210), (120, 560, 420, 130)]
    v.save("lanes")

    v = Veins(23)
    v.trunk([(1400, 860), (900, 1130), (-300, 1010), (190, 700)], 20, 7, twigs=0.15)
    v.trunk([(1420, 240), (1100, -10), (800, 110), (-40, 40)], 15, 3, twigs=0.15)
    v.trunk([(1640, 560), (1800, 480), (1840, 640), (1960, 690)], 15, 8, steps=70, twigs=0.25)
    v.trunk([(1640, 330), (1760, 330), (1850, 180), (1960, 120)], 11, 6, steps=70, twigs=0.25)
    v.trunk([(1620, 800), (1720, 860), (1850, 860), (1960, 960)], 11, 6, steps=70, twigs=0.25)
    v.clear = [(110, 120, 1080, 810)]
    v.save("agent")

    v = Veins(31)
    for x, y, a, w in ((-10, 260, 0.6, 12), (-10, 900, -0.5, 13), (1930, 220, 2.6, 12), (1930, 860, 3.6, 13), (420, -10, 1.0, 10), (1500, -10, 2.2, 10), (560, 1090, -0.9, 10), (1360, 1090, -2.2, 10)):
        v.vein(x, y, a, w * 1.5, 105, 4, 0)
    v.clear = [(190, 120, 1540, 830), (140, 900, 1420, 150)]
    v.save("edge")

    v = Veins(47)
    for p, w in (
        ([(900, 300), (640, 60), (380, 180), (-40, 60)], 17),
        ([(1020, 300), (1280, 60), (1540, 180), (1960, 60)], 17),
        ([(890, 400), (560, 420), (240, 330), (-40, 520)], 14),
        ([(1030, 400), (1360, 420), (1680, 330), (1960, 520)], 14),
        ([(930, 470), (300, 520), (60, 900), (520, 1100)], 13),
        ([(990, 470), (1620, 520), (1860, 900), (1400, 1100)], 13),
    ):
        v.trunk(p, w, 4, twigs=0.15)
    v.clear = [(420, 520, 1080, 480)]
    v.save("logo")


def fonts():
    src = Path("/usr/share/fonts/TTF")
    for name, weight in (("Regular", 400), ("Bold", 700)):
        f = ttLib.TTFont(src / f"JetBrainsMonoNerdFont-{name}.ttf")
        s = subset.Subsetter(subset.Options(layout_features=["kern", "mark"], name_IDs=["*"]))
        s.populate(unicodes=[*range(32, 384), 0x2014, 0x2022, 0x2026, 0x2212, 0x00D7])
        s.subset(f)
        for rec in f["name"].names:
            if rec.nameID in (1, 16):
                rec.string = "JetBrains Mono"
        f["OS/2"].usWeightClass = weight
        f.save(OUT / f"mono-{weight}.ttf")
    shutil.copy(ROOT / "branding/icon/veincast-1024.png", OUT / "mark.png")
    path = (ROOT / "branding/wordmark.txt").read_text().split("\n", 1)[1]
    letters = []
    for part in re.findall(r"M[^Z]*Z", path):
        x = [float(a or b) for a, b in re.findall(r"(-?[\d.]+) -?[\d.]+|H(-?[\d.]+)", part)]
        a, b = min(x), max(x)
        for l in letters:
            if a < l[1] - 8 and b > l[0] + 8:
                l[0], l[1], l[2] = min(a, l[0]), max(b, l[1]), l[2] + part
                break
        else:
            letters.append([a, b, part])
    letters.sort()
    print("letters", len(letters))
    body = "\n".join(f'    "{l[2]}",' for l in letters)
    (HERE / "src/letters.rs").write_text(f"pub const LETTERS: [&str; {len(letters)}] = [\n{body}\n];\n")


rng = np.random.default_rng(7)


def tt(sec):
    return np.arange(int(sec * SR)) / SR


def lp(x, hz, order=2):
    return signal.sosfilt(signal.butter(order, hz, "low", fs=SR, output="sos"), x, axis=0)


def bp(x, a, b):
    return signal.sosfilt(signal.butter(2, (a, b), "band", fs=SR, output="sos"), x)


def save(name, x, peak=0.8):
    x = np.asarray(x)
    wavfile.write(AUDIO / f"{name}.wav", SR, (x / np.abs(x).max() * peak * 32767).astype(np.int16))


def add(mix, at, x, gain=1.0, pan=0.0):
    i = int(at * SR)
    x = x[: max(0, mix.shape[0] - i)]
    mix[i : i + len(x), 0] += x * gain * np.cos((pan + 1) * np.pi / 4) * 1.414
    mix[i : i + len(x), 1] += x * gain * np.sin((pan + 1) * np.pi / 4) * 1.414


def thump(f0=95, f1=42, dur=0.4, decay=9):
    t = tt(dur)
    f = f1 + (f0 - f1) * np.exp(-t * 28)
    return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * decay) * np.minimum(1, t * 400)


def pluck(f, dur=0.7, bright=1800):
    t = tt(dur)
    x = sum(np.sin(2 * np.pi * f * k * t) * np.exp(-t * (5 + 3.4 * k)) / k for k in range(1, 7))
    return lp(x, bright) * np.minimum(1, t * 600)


def bass(f, dur):
    t = tt(dur)
    x = signal.sawtooth(2 * np.pi * f * t) + 0.6 * signal.sawtooth(2 * np.pi * f * 1.006 * t)
    return np.tanh(lp(x, 300, 4) * 1.5) * np.minimum(1, t * 120) * np.minimum(1, (dur - t) * 30)


def drone(f, dur):
    t = tt(dur)
    x = sum(signal.sawtooth(2 * np.pi * f * m * t + p) for m, p in ((1, 0), (1.004, 1), (0.5, 2), (1.498, 0.5)))
    return lp(x, 230, 4) * (0.8 + 0.2 * np.sin(2 * np.pi * t / 4)) * np.minimum(1, t / 0.6) * np.minimum(1, (dur - t) / 0.6)


E_, G_, A_, B_, C_, D_ = 82.41, 98.0, 110.0, 61.74, 65.41, 73.42
RACE_GO, RACE_END = 10.0, 12.96


def music():
    mix = np.zeros((int(END * SR), 2))
    heart = lambda at, g=1.0: (add(mix, at, thump(), 0.6 * g), add(mix, at + 0.2, thump(80, 38, 0.35, 11), 0.4 * g))
    roots = [E_, E_, C_, D_, E_, G_, C_, D_]
    arp = [2, 3, 4, 6, 4.756, 4, 3, 2.378]

    def groove(a, b, drums=1.0, lead=1.0):
        for k in range(int(round((b - a) / (BEAT / 2)))):
            at = a + k * BEAT / 2
            root = roots[int(at // 2) % 8]
            step = int(round(at / (BEAT / 2)))
            add(mix, at, bass(root, BEAT / 2 * 0.86), 0.17 if step % 2 else 0.12)
            if drums and step % 2 == 0:
                add(mix, at, thump(130, 46, 0.28, 14), 0.62 * drums)
            if drums and step % 4 == 2:
                c = bp(rng.standard_normal(int(0.15 * SR)), 1300, 6500) * np.exp(-tt(0.15) * 34)
                add(mix, at, c, 0.20 * drums, 0.1)
            if drums:
                h = bp(rng.standard_normal(int(0.05 * SR)), 7000, 15000) * np.exp(-tt(0.05) * 95)
                add(mix, at + BEAT / 4, h, 0.09 * drums, -0.3 if step % 2 else 0.3)
            note = pluck(root * arp[step % 8], bright=1300 + 1700 * (step % 16) / 16)
            for echo in range(3):
                add(mix, at + echo * BEAT * 0.75, note, 0.12 * lead * 0.45**echo, (-0.5, 0.5, -0.2)[echo])

    add(mix, 0, drone(E_, 6.4), 0.10)
    for at in (0, 1, 2, 3):
        heart(at)
    groove(2, 5, 0, 0.8)
    groove(3, 5, 0.6, 0)
    groove(6, 9.5)
    add(mix, 9.5, drone(E_ / 2, 3.7), 0.16)
    t = tt(RACE_END - RACE_GO)
    rise = np.sin(2 * np.pi * np.cumsum(110 + 60 * (t / t[-1]) ** 2) / SR) * (0.3 + 0.7 * t / t[-1]) * np.minimum(1, (t[-1] - t) * 40)
    add(mix, RACE_GO, rise, 0.05)
    for at in (10.0, 11.0, 12.0):
        heart(at, 0.9)
    groove(13, 21)
    add(mix, 20.9, drone(E_, 2.0), 0.08)
    heart(21.5)
    groove(22, 30, 0.8, 0.9)
    for a, b in ((30.5, 33.5), (33.7, 35.5)):
        add(mix, a, drone(E_ / 2, b - a + 0.2), 0.14)
    groove(35.5, 37.5)
    groove(38, 43.5, 0.75, 1.0)
    for at, f in ((44.0, E_), (45.5, C_), (47.0, D_), (48.0, E_)):
        for k, m in enumerate((2, 3, 4, 4.756 if f == E_ else 5.04, 6)):
            add(mix, at + k * 0.03, pluck(f * m, 2.0, 2400), 0.17, (k - 2) * 0.25)
        add(mix, at, thump(110, 40, 0.7, 5), 0.7)
        add(mix, at, bass(f, 0.95), 0.12)
    add(mix, 43.8, drone(E_, 6.1), 0.08)
    ir = rng.standard_normal((int(1.6 * SR), 2)) * np.exp(-tt(1.6) * 3.8)[:, None]
    ir = np.stack([bp(ir[:, 0], 250, 5200), bp(ir[:, 1], 250, 5200)], 1)
    wet = np.stack([signal.fftconvolve(mix[:, c], ir[:, c])[: len(mix)] for c in (0, 1)], 1)
    mix = np.tanh((mix + wet / np.abs(wet).max() * 0.16) * 1.25)
    fade = np.minimum(1, (END - np.arange(len(mix)) / SR) / 1.2)[:, None]
    save("music", mix * fade, 0.85)


def effects():
    t = tt(0.05)
    save("key", bp(rng.standard_normal(len(t)), 1500, 6000) * np.exp(-t * 160) + 0.5 * np.sin(2 * np.pi * 190 * t) * np.exp(-t * 110), 0.6)
    t = tt(0.12)
    save("tick", np.sin(2 * np.pi * np.cumsum(520 + 500 * np.clip(t / 0.03, 0, 1)) / SR) * np.exp(-t * 48) * np.minimum(1, t * 900), 0.6)
    t = tt(0.35)
    save("stamp", thump(210, 60, 0.35, 16) + 0.5 * bp(rng.standard_normal(len(t)), 500, 3800) * np.exp(-t * 46), 0.8)
    save("dull", lp(thump(90, 48, 0.4, 12) + 0.3 * rng.standard_normal(len(tt(0.4))) * np.exp(-tt(0.4) * 30), 420), 0.7)
    t = tt(1.4)
    save("boom", thump(140, 34, 1.4, 3.6) + 0.25 * lp(rng.standard_normal(len(t)), 300) * np.exp(-t * 7), 0.9)
    t = tt(1.1)
    n = rng.standard_normal(len(t))
    sweep = sum(bp(n, 180 * 2**k, 320 * 2**k) * np.exp(-(((t / 1.0) * 5 - k) ** 2) / 1.2) for k in range(6))
    save("dive", sweep * np.minimum(1, (1.1 - t) * 14), 0.7)
    t = tt(0.5)
    save("swish", bp(rng.standard_normal(len(t)), 500, 3200) * np.sin(np.pi * t / 0.5) ** 2, 0.6)
    save("thumb", thump(330, 150, 0.16, 26), 0.6)


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    AUDIO.mkdir(exist_ok=True)
    jobs = {"veins": [veins], "fonts": [fonts], "sound": [music, effects]}
    for name in sys.argv[1:] or jobs:
        for job in jobs[name]:
            job()
