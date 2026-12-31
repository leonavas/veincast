#!/usr/bin/env python3
"""uv run --no-project --with pillow,numpy python generate.py [PREVIEW_FOLDER]"""

import base64
import io
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
TONES = (14, 34, 56, 88, 122, 170, 225)
BLOOD = ("#5C0010", "#8C0015", "#BC081B", "#E01228", "#F2222F", "#FF3E3C", "#FF6050")
FOLD = "#46000C"
FLAT = {"base": "#86000F", "fold": "#3D000A", "right3": "#A00316", "right2": "#CB0C20", "right1": "#FF3638", "left3": "#DB1428", "left2": "#F92B33", "left1": "#FF6A58"}
M = "icon_main"
THEMED = {
    "base": f"{{{{ mix {M} icon_contrast 45% }}}}",
    "fold": f"{{{{ mix {M} icon_contrast 80% }}}}",
    "right3": f"{{{{ mix {M} icon_contrast 34% }}}}",
    "right2": f"{{{{ mix {M} icon_contrast 18% }}}}",
    "right1": f"{{{{ mix {M} icon_paper 14% }}}}",
    "left3": f"{{{{ mix {M} icon_contrast 8% }}}}",
    "left2": f"{{{{ {M} }}}}",
    "left1": f"{{{{ mix {M} icon_paper 38% }}}}",
}
V = "M20 62C60 170 200 160 300 240C340 272 360 305 375 340L504 642L625 360C650 290 690 240 800 200C900 165 970 140 1004 62C1000 150 960 230 930 300L700 815C665 905 640 962 540 962H470C390 962 350 900 330 850L95 300C60 225 30 150 20 62Z"
SHEETS = {
    "fold": "M412 765C480 860 520 893 565 893C650 893 740 730 850 480L504 480Z",
    "right3": "M560 766C700 710 770 640 850 480L1100 480V0H504V642Z",
    "right2": "M510 690C600 550 790 560 900 350L1100 350V0H504V642Z",
    "right1": "M520 610C610 420 890 340 1008 90L1100 0H504V642Z",
    "left3": "M180 480C280 690 420 820 560 820C620 820 655 795 676 775C640 798 590 780 525 690L504 642V0H-50V480Z",
    "left2": "M22 80C120 360 250 430 330 500C430 580 490 640 530 698L504 642V0H-50V80Z",
    "left1": "M20 62C70 240 220 290 330 365C400 410 430 450 450 515L504 515V0H-50V62Z",
}


def rgb(color):
    return np.array([int(color[i : i + 2], 16) for i in (1, 3, 5)], float)


def art():
    px = np.asarray(Image.open(HERE / "source.png").convert("RGBA")).astype(float)
    color, alpha = px[..., :3], px[..., 3]
    r, b = color[..., 0], color[..., 2]
    fold = np.clip((r - b) / (r + b + 1) / 0.35 + 0.35, 0, 1)[..., None]
    fold = fold * fold * (3 - 2 * fold)
    light = np.clip(color.max(-1) / 235, 0, 1.08)[..., None]
    lum = color @ (0.2126, 0.7152, 0.0722)
    ramp = np.array([rgb(c) for c in BLOOD])
    blood = np.dstack([np.interp(lum, TONES, ramp[:, c]) for c in range(3)])
    out = np.clip(blood * (1 - fold) + rgb(FOLD) * light * fold, 0, 255)
    return Image.fromarray(np.dstack([out, alpha]).round().astype("uint8"), "RGBA")


def flat(colors):
    sheets = "".join(f'    <path fill="{colors[n]}" d="{d}"/>\n' for n, d in SHEETS.items())
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 1024 1024">\n  <title>Veincast</title>\n'
        f'  <clipPath id="v"><path d="{V}"/></clipPath>\n  <g clip-path="url(#v)">\n    <path fill="{colors["base"]}" d="{V}"/>\n{sheets}  </g>\n</svg>\n'
    )


def lockup(im, ink):
    box, d = (HERE / "wordmark.txt").read_text().split("\n")[:2]
    x, y, w, h = map(float, box.split())
    buf = io.BytesIO()
    im.resize((512, 512), Image.LANCZOS).save(buf, "PNG", optimize=True)
    data = base64.b64encode(buf.getvalue()).decode()
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w + 470:g} 420" role="img">\n  <title>Veincast</title>\n'
        f'  <image y="0" width="420" height="420" href="data:image/png;base64,{data}"/>\n'
        f'  <path fill="{ink}" transform="translate({460 - x:g} {-28:g})" d="{d}"/>\n</svg>\n'
    )


def png(text, size, out):
    subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size), "-o", str(out)], input=text.encode(), check=True)


def mix(a, b, t):
    return "#" + "".join(f"{round(x * (1 - t) + y * t):02x}" for x, y in zip(rgb(a), rgb(b)))


def preview(folder):
    folder.mkdir(parents=True, exist_ok=True)
    cells = []
    for d in sorted([*Path("/usr/share/omarchy/themes").iterdir(), *(Path.home() / ".config/omarchy/themes").iterdir()], key=lambda d: d.name):
        ask = lambda flag: subprocess.run(["omarchy-theme-color", "--file", d / "colors.toml", flag], capture_output=True, text=True).stdout
        given = ask("--all") + "".join(f"raw_{line}\n" for line in ask("--raw").splitlines())
        roles = dict(line.split("\t") for line in subprocess.run(["omarchy-theme-icon-palette"], input=given, capture_output=True, text=True).stdout.splitlines())
        ground = dict(line.split("\t")[:2] for line in given.splitlines() if "\t" in line)["background"]
        colors = {}
        for name, value in THEMED.items():
            part = value.strip("{} ").split()
            colors[name] = roles[part[0]] if len(part) == 1 else mix(roles[part[1]], roles[part[2]], int(part[3][:-1]) / 100)
        with tempfile.NamedTemporaryFile(suffix=".png") as big, tempfile.NamedTemporaryFile(suffix=".png") as bar:
            png(flat(colors), 150, big.name)
            png(flat(colors), 24, bar.name)
            subprocess.run(["magick", "-size", "210x170", f"xc:{ground}", big.name, "-geometry", "+6+10", "-composite", bar.name, "-geometry", "+172+72", "-composite", folder / f"{d.name}.png"], check=True)
        cells.append(folder / f"{d.name}.png")
    subprocess.run(["magick", "montage", *cells, "-geometry", "+3+3", "-tile", "7x", folder / "themes.png"], check=True)


def main():
    out = HERE / "icon"
    out.mkdir(exist_ok=True)
    im = art()
    small = flat(FLAT)
    (out / "veincast-small.svg").write_text(small)
    (out / "veincast.svg.tpl").write_text(flat(THEMED))
    for size in (16, 24, 32):
        png(small, size, out / f"veincast-{size}.png")
    for size in (48, 64, 128, 256, 512, 1024):
        im.resize((size, size), Image.LANCZOS).save(out / f"veincast-{size}.png", optimize=True)
    subprocess.run(["magick", *(out / f"veincast-{s}.png" for s in (16, 32, 48)), out / "favicon.ico"], check=True)
    (HERE / "logo.svg").write_text(lockup(im, "#2A0008"))
    (HERE / "logo-dark.svg").write_text(lockup(im, "#FFFFFF"))


if __name__ == "__main__":
    main()
    if sys.argv[1:]:
        preview(Path(sys.argv[1]))
