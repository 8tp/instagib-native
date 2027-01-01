#!/usr/bin/env python3
"""Draws the program's icons from the web game's mark into crates/app/src/ship/icon, and what stands
behind the setup program and the macOS image.

    tools/icons.py            (on a Mac: iconutil makes the .icns)

`mark.svg` there is `public/favicon.svg` of the web game. Nothing but Python is needed. Run it again
when the mark changes; the results are kept in the repository."""

import re
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
OUT = TOOLS.parent / "crates/app/src/ship/icon"
# Behind the mark on a Mac, as on the web game's own touch icon.
TILE = (0x6B, 0x4A, 0x68)
INK = (0x24, 0x17, 0x2C)
# One on which both of Finder's colours for names, black and white, can be read.
GROUND = (0x9A, 0x8A, 0x98)
SUB = 8  # lines per pixel; across it is exact
BEND = 24  # straight pieces for one curve


def colour(text):
    text = text.lstrip("#")
    text = "".join(c * 2 for c in text) if len(text) == 3 else text
    return tuple(int(text[i : i + 2], 16) for i in (0, 2, 4))


def outline(path):
    """The points of a path of one piece. Knows the words the mark is written with."""
    words = re.findall(r"[a-zA-Z]|-?(?:\d+\.?\d*|\.\d+)", path)
    points, at, word = [], (0.0, 0.0), ""
    take = lambda n: [float(words.pop(0)) for _ in range(n)]
    while words:
        if words[0].isalpha():
            word = words.pop(0)
        base = at if word.islower() else (0.0, 0.0)
        match word.lower():
            case "m" | "l":
                x, y = take(2)
                at = (base[0] + x, base[1] + y)
                points.append(at)
            case "h":
                at = (base[0] + take(1)[0], at[1])
                points.append(at)
            case "c":
                n = take(6)
                p = [at] + [(base[0] + x, base[1] + y) for x, y in zip(n[::2], n[1::2])]
                for i in range(1, BEND + 1):
                    t = i / BEND
                    part = [(1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t**3]
                    points.append(tuple(sum(w * q[k] for w, q in zip(part, p)) for k in (0, 1)))
                at = p[3]
            case "z":
                pass
            case _:
                sys.exit(f"mark.svg has a {word!r} now: this script does not know it")
    return points


def box(x, y, w, h, r):
    """A box with round corners."""
    k = 0.5523 * r
    return outline(
        f"M{x + r} {y}L{x + w - r} {y}C{x + w - r + k} {y} {x + w} {y + r - k} {x + w} {y + r}"
        f"L{x + w} {y + h - r}C{x + w} {y + h - r + k} {x + w - r + k} {y + h} {x + w - r} {y + h}"
        f"L{x + r} {y + h}C{x + r - k} {y + h} {x} {y + h - r + k} {x} {y + h - r}"
        f"L{x} {y + r}C{x} {y + r - k} {x + r - k} {y} {x + r} {y}Z"
    )


def shapes():
    """Each shape of the mark with its colour, in parts of its side."""
    svg = (OUT / "mark.svg").read_text()
    side = float(re.search(r'viewBox="0 0 ([\d.]+)', svg).group(1))
    for tag, rest in re.findall(r"<(path|rect) ([^>]*)/>", svg):
        said = dict(re.findall(r'([\w-]+)="([^"]*)"', rest))
        if tag == "path":
            points = outline(said["d"])
        else:
            points = box(*(float(said[k]) for k in ("x", "y", "width", "height", "rx")))
        yield [(x / side, y / side) for x, y in points], colour(said["fill"])


def cover(points, side):
    """How much of each pixel a shape covers."""
    rows = []
    for row in range(side):
        line = [0.0] * (side + 2)
        for sub in range(SUB):
            y, hits = row + (sub + 0.5) / SUB, []
            for (x0, y0), (x1, y1) in zip(points, points[1:] + points[:1]):
                if (y0 <= y) != (y1 <= y):
                    hits.append(x0 + (y - y0) * (x1 - x0) / (y1 - y0))
            hits.sort()
            for a, b in zip(hits[::2], hits[1::2]):
                # What is covered from `a` on, less what is covered from `b` on, as steps to add up.
                for x, sign in ((max(a, 0.0), 1), (min(b, side), -1)):
                    i, part = int(x), x - int(x)
                    line[i] += sign * (1 - part)
                    line[i + 1] += sign * part
        total = 0.0
        for i in range(side):
            total += line[i]
            rows.append(total / SUB)
    return rows


def draw(side, mark=1.0, tile=None):
    """RGBA. `mark`: how much of the side it takes. `tile`: (inset, radius) of the ground, in parts too."""
    layers = []
    if tile:
        inset, radius = tile
        ground = box(inset, inset, 1 - 2 * inset, 1 - 2 * inset, radius)
        layers.append(([(x * side, y * side) for x, y in ground], TILE))
    away = (1 - mark) / 2
    layers += [([((away + x * mark) * side, (away + y * mark) * side) for x, y in p], c) for p, c in shapes()]
    colours, alphas = [(0.0, 0.0, 0.0)] * (side * side), [0.0] * (side * side)
    for points, paint in layers:
        for i, a in enumerate(cover(points, side)):
            if a > 0:
                under = alphas[i] * (1 - a)
                alphas[i] = a + under
                colours[i] = tuple((p * a + c * under) / alphas[i] for p, c in zip(paint, colours[i]))
    out = bytearray()
    for c, a in zip(colours, alphas):
        out += bytes([*(round(v) for v in c), round(255 * min(a, 1))])
    return bytes(out)


def flat(w, h, paint, layers):
    """RGB: shapes in pixels on a ground of one colour."""
    out = bytearray(bytes(paint) * (w * h))
    side = max(w, h)
    for points, colour_of in layers:
        for i, a in enumerate(cover(points, side)):
            x, y = i % side, i // side
            if a > 0 and x < w and y < h:
                at = (y * w + x) * 3
                out[at : at + 3] = bytes(round(p * a + c * (1 - a)) for p, c in zip(colour_of, out[at : at + 3]))
    return bytes(out)


def arrow(k):
    """From the program to the folder, for a window of 600 by 380 that is `k` times as fine."""
    points = [(283, 146), (293, 146), (322, 175), (293, 204), (283, 204), (283, 196), (304, 175), (283, 154)]
    return flat(600 * k, 380 * k, GROUND, [([(x * k, y * k) for x, y in points], INK)])


def beside():
    """Beside the last page of the setup program: 164 by 314, and twice as fine."""
    w, h, mark = 328, 628, 220
    left, top = (w - mark) / 2, (h - mark) / 2
    layers = [([(left + x * mark, top + y * mark) for x, y in p], c) for p, c in shapes()]
    return bmp(w, h, flat(w, h, TILE, layers))


def bmp(w, h, rgb):
    lines = [rgb[y * w * 3 : (y + 1) * w * 3] for y in reversed(range(h))]
    data = b"".join(bytes(v for x in range(w) for v in line[x * 3 : x * 3 + 3][::-1]) + b"\0" * (-w * 3 % 4) for line in lines)
    head = struct.pack("<IiiHHIIiiII", 40, w, h, 1, 24, 0, len(data), 5669, 5669, 0, 0)
    return struct.pack("<2sIII", b"BM", 54 + len(data), 0, 54) + head + data


def png(w, h, pixels):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    line = len(pixels) // h
    lines = b"".join(b"\0" + pixels[i * line : (i + 1) * line] for i in range(h))
    head = struct.pack(">IIBBBBB", w, h, 8, 6 if line == w * 4 else 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(lines, 9)) + chunk(b"IEND", b"")


def ico(sides):
    pictures = [png(s, s, draw(s)) for s in sides]
    out, at = struct.pack("<HHH", 0, 1, len(sides)), 6 + 16 * len(sides)
    for side, data in zip(sides, pictures):
        out += struct.pack("<BBBBHHII", side % 256, side % 256, 0, 0, 1, 32, len(data), at)
        at += len(data)
    return out + b"".join(pictures)


def main():
    (OUT / "instagib.ico").write_bytes(ico([16, 20, 24, 32, 40, 48, 64, 256]))
    (OUT / "window-64.rgba").write_bytes(draw(64))
    (OUT / "instagib-256.png").write_bytes(png(256, 256, draw(256, mark=0.94)))
    (TOOLS / "windows-setup/side.bmp").write_bytes(beside())
    for k, name in ((1, "back.png"), (2, "back@2x.png")):
        (TOOLS / "macos-image" / name).write_bytes(png(600 * k, 380 * k, arrow(k)))
    if sys.platform != "darwin":
        return
    with tempfile.TemporaryDirectory() as folder:
        icons = Path(folder) / "instagib.iconset"
        icons.mkdir()
        # Apple's grid: 824 of 1024 wide, corners of 185.
        tile = (100 / 1024, 185 / 1024)
        drawn = {s: png(s, s, draw(s, 0.6, tile)) for s in (16, 32, 64, 128, 256, 512, 1024)}
        for side in (16, 32, 128, 256, 512):
            (icons / f"icon_{side}x{side}.png").write_bytes(drawn[side])
            (icons / f"icon_{side}x{side}@2x.png").write_bytes(drawn[side * 2])
        subprocess.run(["iconutil", "-c", "icns", icons, "-o", OUT / "instagib.icns"], check=True)


main()
