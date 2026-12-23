#!/usr/bin/env python3
"""Build app.ico (and a preview sheet) from assets/app-icon.svg.

Renders the SVG at every icon size with Inkscape, then packs the PNG frames into a
multi-resolution .ico (PNG-compressed frames, supported since Vista). stdlib only.

    python3 assets/build_app_icon.py

Look for the Inkscape binary via $INKSCAPE, then the usual install paths.
"""
import os
import pathlib
import shutil
import struct
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
SVG = ROOT / "assets" / "app-icon.svg"
OUT = ROOT / "app.ico"
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]

CANDIDATES = [
    os.environ.get("INKSCAPE", ""),
    r"C:\Program Files\Inkscape\bin\inkscape.exe",
    r"C:\Program Files\Inkscape\bin\inkscape.com",
    "/Applications/Inkscape.app/Contents/MacOS/inkscape",
    shutil.which("inkscape") or "",
]


def find_inkscape() -> str:
    for c in CANDIDATES:
        if c and pathlib.Path(c).is_file():
            return c
    sys.exit("Inkscape not found; set INKSCAPE to the binary")


def main() -> None:
    inkscape = find_inkscape()
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="tbm-icon-"))
    frames = []
    for s in SIZES:
        png = tmp / f"ic_{s}.png"
        subprocess.run(
            [
                inkscape,
                str(SVG),
                "--export-type=png",
                f"--export-width={s}",
                "--export-background-opacity=0",
                f"--export-filename={png}",
            ],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        data = png.read_bytes()
        if data[:8] != b"\x89PNG\r\n\x1a\n":
            sys.exit(f"Inkscape did not write a PNG for {s}px")
        w, h = struct.unpack(">II", data[16:24])
        if (w, h) != (s, s):
            sys.exit(f"size mismatch for {s}px: got {w}x{h}")
        frames.append((s, data))

    out = bytearray(struct.pack("<HHH", 0, 1, len(frames)))
    offset = 6 + 16 * len(frames)
    for s, data in frames:
        dim = 0 if s == 256 else s  # 0 means 256 in the ICONDIRENTRY
        out += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    for _, data in frames:
        out += data
    OUT.write_bytes(bytes(out))
    shutil.rmtree(tmp, ignore_errors=True)
    print(f"wrote {OUT} ({len(out)} bytes, sizes {SIZES}) — rebuild the exe so it is embedded")


if __name__ == "__main__":
    main()
