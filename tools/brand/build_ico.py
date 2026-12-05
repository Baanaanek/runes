"""Builds assets/runes.ico from assets/brand/runes-icon.png.

The brand mark has one source: the 1024 px raster in assets/brand. Both SVG
files only wrap that raster (an embedded PNG, no vector paths), and the
shading and shadow of the mark live in the raster itself. The ICO is derived
from it, never edited on its own.

    python -I tools/brand/build_ico.py           # writes assets/runes.ico
    python -I tools/brand/build_ico.py --check   # compares, writes nothing

Needs Pillow. --check exits with 1 when a frame of the shipped ICO differs
from the one this script would write.
"""

import base64
import re
import sys
from pathlib import Path

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "assets" / "brand" / "runes-icon.png"
ICO = ROOT / "assets" / "runes.ico"
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]


def frames(source):
    return {size: source.resize((size, size), Image.LANCZOS) for size in SIZES}


def embedded(svg):
    """The raster inside one of the brand SVGs."""
    text = svg.read_text(encoding="utf-8")
    match = re.search(r"data:image/png;base64,([A-Za-z0-9+/=\s]+)", text)
    from io import BytesIO

    return Image.open(BytesIO(base64.b64decode(re.sub(r"\s", "", match.group(1))))).convert("RGBA")


def check(source):
    problems = []
    for name in ("runes-icon", "runes-logo"):
        png = Image.open(ROOT / "assets" / "brand" / f"{name}.png").convert("RGBA")
        inside = embedded(ROOT / "assets" / "brand" / f"{name}.svg")
        if png.size != inside.size or ImageChops.difference(png, inside).getbbox():
            problems.append(f"{name}.svg does not embed {name}.png")
    shipped = Image.open(ICO)
    for size, expected in frames(source).items():
        shipped.size = (size, size)
        frame = shipped.convert("RGBA")
        if frame.size != expected.size or ImageChops.difference(frame, expected).getbbox():
            problems.append(f"runes.ico frame {size} differs from the source")
    return problems


def main():
    source = Image.open(SOURCE).convert("RGBA")
    if "--check" in sys.argv:
        problems = check(source)
        for problem in problems:
            print(problem)
        print("brand assets agree" if not problems else f"{len(problems)} problem(s)")
        sys.exit(1 if problems else 0)
    source.save(ICO, sizes=[(size, size) for size in SIZES])
    print(f"wrote {ICO.relative_to(ROOT)} with {len(SIZES)} sizes")


if __name__ == "__main__":
    main()
