"""Small helpers for the demo scripts. Standard library only; run with `python3 -I`.

  component <package.zbot> <out.wasm>     copy the WebAssembly component out of a package
  world <component.wasm>                  the zaun:bot WIT versions the component imports
  icon <out.png> <glyph> <rgb1> <rgb2>    a 256 px square icon: gradient tile and a glyph
  screenshot <out.png> <rgb> <rows>       a 960x540 stylised chat window (no text)

Glyphs: ping, poll, feedback, welcome, music. Colours are hex like 2b6cb0.
The package layout is "ZBOT" 0x01, then u32-length header, a 3374-byte signature, and
u32-length manifest and component, all lengths big-endian.
"""

import math
import re
import struct
import sys
import zlib

SIGNATURE_LEN = 3374


def component(src, dst):
    data = open(src, "rb").read()
    if data[:5] != b"ZBOT\x01":
        sys.exit(f"{src}: not a .zbot package")
    at = 5

    def part():
        nonlocal at
        (n,) = struct.unpack(">I", data[at : at + 4])
        at += 4
        chunk = data[at : at + n]
        at += n
        return chunk

    part()
    at += SIGNATURE_LEN
    part()
    wasm = part()
    if at != len(data) or wasm[:4] != b"\0asm":
        sys.exit(f"{src}: unexpected package layout")
    open(dst, "wb").write(wasm)


def world(path):
    """Prints the versions of the zaun:bot interfaces a component names, like 0.1.0."""
    data = open(path, "rb").read()
    found = re.findall(rb"zaun:bot/[a-z-]+@([0-9]+\.[0-9]+\.[0-9]+)", data)
    print(" ".join(sorted({v.decode() for v in found})))


def png(path, width, height, pixel):
    """Writes an 8-bit RGBA PNG; `pixel(x, y)` returns (r, g, b, a)."""
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        for x in range(width):
            raw.extend(pixel(x, y))

    def chunk(kind, body):
        crc = zlib.crc32(kind + body) & 0xFFFFFFFF
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", crc)

    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    out = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head)
    out += chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")
    open(path, "wb").write(out)


def rgb(text):
    return tuple(int(text[i : i + 2], 16) for i in (0, 2, 4))


def mix(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def cover(d):
    """Coverage of a pixel whose centre is `d` pixels outside a shape."""
    return max(0.0, min(1.0, 0.5 - d))


def round_rect(px, py, x0, y0, x1, y1, r):
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    hx, hy = (x1 - x0) / 2 - r, (y1 - y0) / 2 - r
    qx, qy = abs(px - cx) - hx, abs(py - cy) - hy
    outside = math.hypot(max(qx, 0), max(qy, 0))
    return outside + min(max(qx, qy), 0) - r


def circle(px, py, cx, cy, r):
    return math.hypot(px - cx, py - cy) - r


def segment(px, py, ax, ay, bx, by, w):
    dx, dy = bx - ax, by - ay
    t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
    return math.hypot(px - ax - t * dx, py - ay - t * dy) - w / 2


GLYPHS = {
    "ping": lambda x, y: min(
        abs(circle(x, y, 128, 128, 62)) - 9,
        abs(circle(x, y, 128, 128, 34)) - 8,
        circle(x, y, 128, 128, 13),
    ),
    "poll": lambda x, y: min(
        round_rect(x, y, 66, 120, 100, 190, 8),
        round_rect(x, y, 111, 70, 145, 190, 8),
        round_rect(x, y, 156, 100, 190, 190, 8),
    ),
    "feedback": lambda x, y: min(
        abs(round_rect(x, y, 60, 66, 196, 162, 26)) - 8,
        segment(x, y, 92, 162, 80, 196, 16),
        segment(x, y, 92, 104, 164, 104, 14),
        segment(x, y, 92, 130, 140, 130, 14),
    ),
    "welcome": lambda x, y: min(
        abs(round_rect(x, y, 58, 78, 198, 178, 16)) - 8,
        segment(x, y, 66, 88, 128, 136, 15),
        segment(x, y, 190, 88, 128, 136, 15),
    ),
    "music": lambda x, y: min(
        circle(x, y, 98, 176, 26),
        segment(x, y, 120, 176, 120, 66, 14),
        segment(x, y, 120, 70, 172, 92, 14),
        segment(x, y, 172, 92, 172, 128, 14),
    ),
}


def icon(path, glyph, c1, c2):
    shape = GLYPHS[glyph]
    a, b = rgb(c1), rgb(c2)

    def pixel(x, y):
        px, py = x + 0.5, y + 0.5
        tile = cover(round_rect(px, py, 0, 0, 256, 256, 56))
        if tile == 0:
            return (0, 0, 0, 0)
        base = mix(a, b, (px + py) / 512)
        ink = cover(shape(px, py))
        colour = mix(base, (255, 255, 255), ink)
        return colour + (round(255 * tile),)

    png(path, 256, 256, pixel)


def screenshot(path, accent, rows):
    """A dark chat window: a sidebar, `rows` message lines and a card in the accent colour."""
    acc = rgb(accent)
    bg, side, line = (30, 32, 38), (22, 24, 29), (70, 74, 84)
    bars = []
    for i in range(int(rows)):
        y = 70 + i * 64
        bars.append((y, 330 + (i * 97) % 260))

    def pixel(x, y):
        px, py = x + 0.5, y + 0.5
        if px < 200:
            hit = any(abs(py - (60 + k * 44)) < 10 and 30 < px < 170 for k in range(6))
            return (line if hit else side) + (255,)
        for i, (top, length) in enumerate(bars):
            if circle(px, py, 250, top + 14, 18) < 0:
                return (acc if i % 2 else (120, 126, 140)) + (255,)
            if round_rect(px, py, 284, top, 284 + length, top + 12, 6) < 0:
                return line + (255,)
            if round_rect(px, py, 284, top + 20, 284 + length * 0.6, top + 30, 5) < 0:
                return (52, 55, 63, 255)
        card = round_rect(px, py, 284, 400, 760, 500, 10)
        if card < 0:
            if px < 290:
                return acc + (255,)
            return (40, 43, 50, 255)
        return bg + (255,)

    png(path, 960, 540, pixel)


def main():
    cmd, args = sys.argv[1], sys.argv[2:]
    if cmd == "component":
        component(*args)
    elif cmd == "world":
        world(*args)
    elif cmd == "icon":
        icon(*args)
    elif cmd == "screenshot":
        screenshot(*args)
    else:
        sys.exit(f"unknown command {cmd}")


if __name__ == "__main__":
    main()
