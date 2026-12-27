# SPDX-License-Identifier: GPL-3.0-only
"""Draws assets/screenry.ico and assets/screenry.png, the logo (standard library only).

A cream monitor on a dark tile; one half of its screen is lit: a chosen layout.
Everything sits on whole pixels. The tray draws the same mark without the tile
at run time (src/ui/mark.rs).

    python tools/make_icon.py                  the two files in assets/
    python tools/make_icon.py SIZE FILE.png    one more PNG, e.g. for a website
"""

import struct
import sys
import zlib
from pathlib import Path

SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)
SUBROWS = 8

TILE = ((0x1F, 0x3A, 0x40), (0x0C, 0x18, 0x1C))
BODY = ((0xFF, 0xF9, 0xEF), (0xEB, 0xDD, 0xC8))
LIT = ((0x9A, 0xE6, 0xEC), (0x3F, 0xB4, 0xC0))
RIM = (0xFF, 0xFF, 0xFF)
RIM_ALPHA = 0x22 / 255


class Path2:
    """A closed outline built from lines and curves."""

    def __init__(self, x, y):
        self.points = [(x, y)]

    def line(self, x, y):
        self.points.append((x, y))

    def curve(self, *controls):
        """A Bezier from the last point through the control points."""
        nodes = [self.points[-1], *controls]
        for step in range(1, 17):
            t = step / 16
            level = nodes
            while len(level) > 1:
                level = [
                    (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
                    for a, b in zip(level, level[1:])
                ]
            self.points.append(level[0])


def rounded(box, r):
    left, top, right, bottom = box
    path = Path2(left, top + r)
    path.curve((left, top), (left + r, top))
    path.line(right - r, top)
    path.curve((right, top), (right, top + r))
    path.line(right, bottom - r)
    path.curve((right, bottom), (right - r, bottom))
    path.line(left + r, bottom)
    path.curve((left, bottom), (left, bottom - r))
    return path.points


def shapes(size):
    """(tile radius, [(outline, inner outline or None, colours)]) in pixels."""
    # The mark takes the middle 3/4 of the tile, on a 16 x 16 grid.
    mark = round(size * 0.75 / 2) * 2
    edge = (size - mark) // 2

    def at(v):
        return edge + round(v * mark / 16)

    line = max(1, round(mark / 11))
    gap = max(1, round(mark / 18))
    frame = (at(0), at(1), size - at(0), at(12))
    radius = mark / 9
    hole = tuple(v + d for v, d in zip(frame, (line, line, -line, -line)))
    lit = (hole[0] + gap, hole[1] + gap, size // 2, hole[3] - gap)
    middle = size / 2
    stem = max(1, round(mark / 12))
    foot = (at(4), at(14.5), size - at(4), at(14.5) + line)
    neck = (middle - stem, frame[3], middle + stem, foot[1])
    return size * 0.22, [
        (rounded(frame, radius), rounded(hole, max(radius - line, 0)), BODY),
        (rounded(neck, 0), None, BODY),
        (rounded(foot, min(line / 2, 6)), None, BODY),
        (rounded(lit, max(radius - line - gap, 0.5)), None, LIT),
    ]


def coverage(outline, size):
    """How much of each pixel `outline` covers, 0 to 1."""
    pixels = [[0.0] * size for _ in range(size)]
    edges = list(zip(outline, outline[1:] + outline[:1]))
    for row in range(size):
        for sub in range(SUBROWS):
            y = row + (sub + 0.5) / SUBROWS
            crossings = sorted(
                x0 + (y - y0) * (x1 - x0) / (y1 - y0)
                for (x0, y0), (x1, y1) in edges
                if (y0 <= y) != (y1 <= y)
            )
            for start, end in zip(crossings[::2], crossings[1::2]):
                for x in range(max(int(start), 0), min(int(end) + 1, size)):
                    part = min(end, x + 1) - max(start, x)
                    if part > 0:
                        pixels[row][x] += part / SUBROWS
    return pixels


def mix(colors, t):
    t = min(max(t, 0.0), 1.0)
    return [a + (b - a) * t for a, b in zip(*colors)]


def render(size):
    radius, drawn = shapes(size)
    edge = max(1.0, size / 256)
    tile = coverage(rounded((0, 0, size, size), radius), size)
    inner = coverage(
        rounded((edge, edge, size - edge, size - edge), max(radius - edge, 0)), size
    )
    parts = []
    for outline, hole, colors in drawn:
        ys = [y for _, y in outline]
        cover = coverage(outline, size)
        if hole:
            cut = coverage(hole, size)
            cover = [[max(a - b, 0) for a, b in zip(*r)] for r in zip(cover, cut)]
        parts.append((cover, colors, min(ys), max(ys)))
    pixels = []
    for y in range(size):
        row = []
        for x in range(size):
            alpha = min(tile[y][x], 1.0)
            if alpha <= 0:
                row.append((0, 0, 0, 0))
                continue
            color = mix(TILE, (x + y) / (2 * size))
            rim = max(alpha - inner[y][x], 0.0) / alpha * RIM_ALPHA
            color = [c + (r - c) * rim for c, r in zip(color, RIM)]
            for cover, colors, top, bottom in parts:
                part = min(cover[y][x], 1.0)
                if part > 0:
                    paint = mix(colors, (y + 0.5 - top) / (bottom - top))
                    color = [c + (p - c) * part for c, p in zip(color, paint)]
            row.append((*(round(c) for c in color), round(255 * alpha)))
        pixels.append(row)
    return pixels


def png(pixels):
    size = len(pixels)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    raw = bytearray()
    above = bytes(size * 4)
    for row in pixels:
        line = bytes(v for p in row for v in p)
        # The "up" filter: gradients compress far better with it.
        raw += b"\x02" + bytes((a - b) & 0xFF for a, b in zip(line, above))
        above = line
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def bitmap(pixels):
    """32-bit icon image: header with doubled height, BGRA bottom-up, AND mask."""
    size = len(pixels)
    header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    colors = b"".join(
        bytes((b, g, r, a)) for row in reversed(pixels) for r, g, b, a in row
    )
    stride = (size + 31) // 32 * 4
    mask = bytearray()
    for row in reversed(pixels):
        line = bytearray(stride)
        for x, pixel in enumerate(row):
            if pixel[3] == 0:
                line[x // 8] |= 0x80 >> (x % 8)
        mask += line
    return header + colors + bytes(mask)


def main():
    if len(sys.argv) == 3:
        Path(sys.argv[2]).write_bytes(png(render(int(sys.argv[1]))))
        return
    # PNG entries from 40 px up keep the program small.
    images = [(s, png(render(s)) if s >= 40 else bitmap(render(s))) for s in SIZES]
    out = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    for size, data in images:
        dim = size % 256
        out += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    out += b"".join(data for _, data in images)
    target = Path(__file__).resolve().parent.parent / "assets" / "screenry.ico"
    target.write_bytes(out)
    sizes = ", ".join(f"{s}: {len(d)}" for s, d in images)
    print(f"{target}: {len(out)} bytes ({sizes})")
    logo = target.with_suffix(".png")
    logo.write_bytes(png(render(256)))
    print(f"{logo}: {logo.stat().st_size} bytes")


if __name__ == "__main__":
    main()
