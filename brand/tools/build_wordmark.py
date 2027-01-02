#!/usr/bin/env python3
"""Build a Themis sub-product lockup in the Black Ops One orbit system.

The base THEMIS wordmark is fixed. A product descriptor (for example LANG,
VCS or DATABASE) is added below the wordmark, right-aligned under it, in the
same stencil face. Sub-product lockups use the compact orbit.

This tool outlines the wordmark from the bundled font, so generated SVGs do
not depend on an installed font.

Requires: fonttools (pip install fonttools)

Examples:
    python3 brand/tools/build_wordmark.py --descriptor VCS \\
        --out brand/examples/themis-vcs.svg
    python3 brand/tools/build_wordmark.py --descriptor DATABASE \\
        --theme inverse --out brand/examples/themis-database-inverse.svg

If --out is omitted, the SVG is written to standard output.
"""

from __future__ import annotations

import argparse
import math
import sys
from pathlib import Path

try:
    from fontTools.pens.svgPathPen import SVGPathPen
    from fontTools.ttLib import TTFont
except ImportError:  # pragma: no cover - environment check
    raise SystemExit(
        "fontTools is required: python3 -m pip install fonttools"
    )

BRAND_ROOT = Path(__file__).resolve().parent.parent
FONT_PATH = BRAND_ROOT / "fonts" / "BlackOpsOne-Regular.ttf"

# Master wordmark geometry (shared with the supplied assets).
VIEWBOX_W = 1140
VIEWBOX_H = 800
BASE_CAP = 160.0
BASE_BASE = 465.0
BASE_X = 60.0
BASE_TRACK = 24.0
TARGET_WIDTH = 833.2
DESC_CAP = 42.0
DESC_TRACK = 20.0
DESC_BASE = 550.0
MAX_DESC_RATIO = 0.90
MIN_DESC_CAP = 20.0

LIGHT = {
    "ink": "#050505",
    "arc": "#BCBCBE",
    "map": {},
}
INVERSE = {
    "ink": "#F4F4F4",
    "arc": "#8A8A8C",
    "map": {
        "#050505": "#F4F4F4",
        "#4A4A4C": "#BDBDBF",
        "#6E6E70": "#C9C9CB",
        "#7A7A7C": "#BDBDBF",
        "#8B8B8D": "#B0B0B2",
        "#A8A8AA": "#969698",
        "#B0B0B2": "#8E8E90",
    },
}

ORBIT_CX = 755.0
ORBIT_CY = 385.0
ORBIT_R = 310.0
ORBIT_DOTS = [
    (-100, 8, "#050505"),
    (-78, 14, "#7A7A7C"),
    (-56, 9, "#A8A8AA"),
    (-33, 20, "#050505"),
    (28, 10, "#050505"),
    (51, 16, "#7A7A7C"),
    (74, 8, "#A8A8AA"),
    (98, 12, "#050505"),
]
ORBIT_EXTRA = [
    (1090, 260, 10, "#4A4A4C"),
    (1088, 520, 11, "#4A4A4C"),
    (920, 620, 9, "#7A7A7C"),
]
ORBIT_SQUARES = [
    (930, 124, 9, "#050505"),
    (1010, 190, 7, "#8B8B8D"),
    (1006, 642, 9, "#050505"),
    (870, 666, 6, "#4A4A4C"),
]


def colour(theme: dict, value: str) -> str:
    return theme["map"].get(value, value)


def load_font():
    if not FONT_PATH.is_file():
        raise SystemExit(f"font file not found: {FONT_PATH}")
    return TTFont(str(FONT_PATH))


def make_paths(font, text: str, x0: float, base: float, cap_px: float, tracking: float, xscale: float):
    """Return (svg path elements, width) for outlined text."""
    glyphs = font.getGlyphSet()
    cmap = font.getBestCmap()
    cap = font["OS/2"].sCapHeight
    scale = cap_px / cap
    x = x0
    parts = []
    for index, char in enumerate(text):
        if char == " ":
            advance = font["hmtx"][cmap[32]][0] * scale * xscale
        else:
            if ord(char) not in cmap:
                raise SystemExit(f"glyph not available in Black Ops One: {char!r}")
            name = cmap[ord(char)]
            pen = SVGPathPen(glyphs)
            glyphs[name].draw(pen)
            path = pen.getCommands()
            if path:
                parts.append(
                    f'<path d="{path}" transform="translate({x:.2f} {base}) '
                    f'scale({scale * xscale:.6f} -{scale:.6f})"/>'
                )
            advance = font["hmtx"][name][0] * scale * xscale
        x += advance
        if index < len(text) - 1:
            x += tracking
    return parts, x - x0


def arc_path(cx: float, cy: float, r: float, t0: float, t1: float, step: float = 2.0) -> str:
    points = []
    t = t0
    while t <= t1:
        a = math.radians(t)
        points.append((cx + r * math.cos(a), cy + r * math.sin(a)))
        t += step
    a = math.radians(t1)
    points.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    return "M " + " L ".join(f"{x:.1f} {y:.1f}" for x, y in points)


def circle(x: float, y: float, r: float, fill: str) -> str:
    return f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r:.1f}" fill="{fill}"/>'


def square(x: float, y: float, size: float, fill: str) -> str:
    return (
        f'<rect x="{-size / 2:.1f}" y="{-size / 2:.1f}" width="{size}" height="{size}" '
        f'fill="{fill}" transform="translate({x:.1f} {y:.1f})"/>'
    )


def compact_orbit(theme: dict) -> str:
    lines = [
        '<g fill="none" stroke-linecap="round">',
        f'  <path d="{arc_path(ORBIT_CX, ORBIT_CY, ORBIT_R, -126, 126)}" '
        f'stroke="{theme["arc"]}" stroke-width="3.2"/>',
        "</g>",
        "<g>",
    ]
    for t, r, c in ORBIT_DOTS:
        x = ORBIT_CX + (ORBIT_R - 6) * math.cos(math.radians(t))
        y = ORBIT_CY + (ORBIT_R - 6) * math.sin(math.radians(t))
        lines.append("  " + circle(x, y, r, colour(theme, c)))
    for x, y, r, c in ORBIT_EXTRA:
        lines.append("  " + circle(x, y, r, colour(theme, c)))
    for x, y, size, c in ORBIT_SQUARES:
        lines.append("  " + square(x, y, size, colour(theme, c)))
    lines.append("  " + circle(1010, 390, 34, colour(theme, "#050505")))
    lines.append("</g>")
    return "\n  ".join(lines)


def build(descriptor: str, theme: dict) -> str:
    descriptor = descriptor.strip().upper()
    if not descriptor:
        raise SystemExit("descriptor must not be empty")
    if len(descriptor) > 32:
        raise SystemExit("descriptor is too long (maximum 32 characters)")

    font = load_font()
    cap = font["OS/2"].sCapHeight
    cmap = font.getBestCmap()
    advances = sum(font["hmtx"][cmap[ord(c)]][0] for c in "THEMIS")
    xscale = (TARGET_WIDTH - 5 * BASE_TRACK) / (advances * (BASE_CAP / cap))
    base_paths, base_width = make_paths(font, "THEMIS", BASE_X, BASE_BASE, BASE_CAP, BASE_TRACK, xscale)

    desc_cap = DESC_CAP
    desc_track = DESC_TRACK
    _, desc_width = make_paths(font, descriptor, 0.0, DESC_BASE, desc_cap, desc_track, xscale)
    max_width = base_width * MAX_DESC_RATIO
    if desc_width > max_width:
        factor = max_width / desc_width
        desc_cap *= factor
        desc_track *= factor
        if desc_cap < MIN_DESC_CAP:
            raise SystemExit(
                "descriptor is too wide for the lockup even after shrinking; "
                "shorten it or request a custom layout"
            )
        _, desc_width = make_paths(font, descriptor, 0.0, DESC_BASE, desc_cap, desc_track, xscale)

    desc_x = BASE_X + base_width - desc_width
    desc_paths, _ = make_paths(font, descriptor, desc_x, DESC_BASE, desc_cap, desc_track, xscale)

    title = f"Themis {descriptor} - Orbit lockup"
    body = "\n".join("    " + p for p in base_paths)
    desc = "\n".join("    " + p for p in desc_paths)
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {VIEWBOX_W} {VIEWBOX_H}" width="{VIEWBOX_W}" height="{VIEWBOX_H}" role="img" aria-labelledby="orbit-product-title">
  <title id="orbit-product-title">{title}</title>
  {compact_orbit(theme)}
  <g fill="{theme['ink']}">
{body}
{desc}
  </g>
</svg>
'''


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        description="Build a Themis sub-product lockup (THEMIS + descriptor) with the compact orbit."
    )
    parser.add_argument("--descriptor", required=True, help="Product name, e.g. VCS, DATABASE, LANG")
    parser.add_argument("--theme", choices=("light", "inverse"), default="light")
    parser.add_argument("--out", help="Output SVG path; omit to write to standard output")
    args = parser.parse_args(argv)

    theme = INVERSE if args.theme == "inverse" else LIGHT
    svg = build(args.descriptor, theme)
    if args.out:
        out = Path(args.out)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(svg, encoding="utf-8")
        print(f"wrote {out}")
    else:
        sys.stdout.write(svg)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
