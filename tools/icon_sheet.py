#!/usr/bin/env python3
"""Renders icons/contact-sheet.png: every icon at 96 px and 24 px in SolidCraft's light and dark icon
palettes, with Inkscape (on the PATH, or named by INKSCAPE).
usage: python3 tools/icon_sheet.py"""
import os
import re
import shutil
import subprocess
from pathlib import Path

ICONS = Path(__file__).resolve().parent.parent / "icons"
ORDER = ["gears", "spur", "helical", "herringbone", "bevel", "hypoid", "worm", "worm-wheel",
         "internal", "planetary", "rack", "cycloidal", "cycloidal-drive", "edit", "hand-right", "hand-left",
         "drives", "planetary-gearbox", "gear-train", "cycloidal-reducer", "pulley", "sprocket", "ratchet", "geneva"]
# Role colours as SVGs name them (their light values) and as the dark theme shows them, from
# SolidCraft's crates/look/icons/design/palette.toml.
DARK = {"#34465b": "#1f2021", "#e2e8ef": "#8da3c3", "#b8c3cf": "#6d81a2", "#8e9faf": "#546782",
        "#b9ddf8": "#4ea1dc", "#328bd3": "#3287d1", "#236ead": "#2976b8"}
THEMES = {"light": ("#f4f6f9", "#334155"), "dark": ("#252a33", "#cfd6df")}
BIG, SMALL, PAD, COLUMNS = 96, 24, 12, 8


def inkscape():
    found = os.environ.get("INKSCAPE") or shutil.which("inkscape")
    default = Path(r"C:\Program Files\Inkscape\bin\inkscape.exe")
    return found or (str(default) if default.exists() else None)


def main() -> None:
    cell_w, cell_h = BIG + SMALL + 3 * PAD, BIG + 2 * PAD + 14
    rows = -(-len(ORDER) // COLUMNS)
    width, panel_h = COLUMNS * cell_w, rows * cell_h
    parts = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{2 * panel_h}" '
             f'viewBox="0 0 {width} {2 * panel_h}">']
    for t, (theme, (bg, ink)) in enumerate(THEMES.items()):
        parts.append(f'<rect x="0" y="{t * panel_h}" width="{width}" height="{panel_h}" fill="{bg}"/>')
        for i, name in enumerate(ORDER):
            body = re.sub(r"^.*?<svg[^>]*>|</svg>\s*$|<title>.*?</title>", "", (ICONS / f"{name}.svg").read_text(
                encoding="utf-8"), flags=re.S)
            if theme == "dark":
                body = re.sub(r'#[0-9a-f]{6}', lambda m: DARK.get(m.group(0), m.group(0)), body)
            x, y = (i % COLUMNS) * cell_w + PAD, t * panel_h + (i // COLUMNS) * cell_h + PAD
            parts.append(f'<svg x="{x}" y="{y}" width="{BIG}" height="{BIG}" viewBox="0 0 64 64">{body}</svg>')
            parts.append(f'<svg x="{x + BIG + PAD}" y="{y + BIG - SMALL}" width="{SMALL}" height="{SMALL}" '
                         f'viewBox="0 0 64 64">{body}</svg>')
            parts.append(f'<text x="{x}" y="{y + BIG + 14}" font-family="Segoe UI, Arial, sans-serif" font-size="12" '
                         f'fill="{ink}">{name}</text>')
    parts.append("</svg>")
    sheet = ICONS.parent / "target" / "contact-sheet.svg"
    sheet.parent.mkdir(exist_ok=True)
    sheet.write_text("\n".join(parts), encoding="utf-8")
    exe = inkscape()
    if not exe:
        raise SystemExit("icon_sheet.py needs Inkscape: put it on the PATH or name it with INKSCAPE")
    out = ICONS / "contact-sheet.png"
    subprocess.run([exe, str(sheet), "--export-type=png", f"--export-filename={out}"], check=True, capture_output=True)
    print(f"wrote {out}")


main()
