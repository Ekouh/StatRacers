"""Draws the statistic symbols that belong to StatRacers itself: python tools/stat_icons.py
White shapes with dark details on a see-through ground, 112 x 112, like the other symbols in assets/icons/stats.
Every shape is a function that tells how far a point is outside of it (inside is negative). Needs only Python."""
import math, struct, zlib
from pathlib import Path

SIZE, WHITE, DARK = 112, 255, 17
OUT = Path(__file__).resolve().parents[1] / "assets/icons/stats"


def circle(x, y, r): return lambda px, py: math.hypot(px - x, py - y) - r


def line(x1, y1, x2, y2, width):
    """A line with round ends."""
    dx, dy = x2 - x1, y2 - y1
    def far(px, py):
        t = min(1, max(0, ((px - x1) * dx + (py - y1) * dy) / (dx * dx + dy * dy)))
        return math.hypot(px - x1 - t * dx, py - y1 - t * dy) - width / 2
    return far


def path(points, width): return either(*(line(*a, *b, width) for a, b in zip(points, points[1:])))


def arc(x, y, r, start, end, width):
    """Part of a ring with round ends; degrees, clockwise from the right."""
    middle, half = math.radians((start + end) / 2), math.radians((end - start) / 2)
    tips = [(x + r * math.cos(math.radians(a)), y + r * math.sin(math.radians(a))) for a in (start, end)]
    def far(px, py):
        a = (math.atan2(py - y, px - x) - middle + math.pi) % (2 * math.pi) - math.pi
        d = abs(math.hypot(px - x, py - y) - r) if abs(a) <= half else min(math.hypot(px - tx, py - ty) for tx, ty in tips)
        return d - width / 2
    return far


def shape(points, grow=0):
    """A filled outline; `grow` makes it bigger with round corners."""
    edges = list(zip(points, points[1:] + points[:1]))
    def far(px, py):
        inside, d = False, 1e9
        for (x1, y1), (x2, y2) in edges:
            dx, dy = x2 - x1, y2 - y1
            t = min(1, max(0, ((px - x1) * dx + (py - y1) * dy) / (dx * dx + dy * dy)))
            d = min(d, math.hypot(px - x1 - t * dx, py - y1 - t * dy))
            if (y1 > py) != (y2 > py) and px < x1 + (py - y1) * dx / dy: inside = not inside
        return (-d if inside else d) - grow
    return far


def box(x1, y1, x2, y2, round=0): return shape([(x1 + round, y1 + round), (x2 - round, y1 + round), (x2 - round, y2 - round), (x1 + round, y2 - round)], round)
def either(*all): return lambda px, py: min(f(px, py) for f in all)
def both(*all): return lambda px, py: max(f(px, py) for f in all)


def bend(points, steps=14):
    """A smooth outline through pairs of (corner, handle): quadratic curves."""
    out = []
    for (a, h), (b, _) in zip(points, points[1:] + points[:1]):
        out.append(a)
        if h: out += [tuple((1 - t) ** 2 * a[i] + 2 * t * (1 - t) * h[i] + t * t * b[i] for i in (0, 1)) for t in (n / steps for n in range(1, steps))]
    return out


def pace():
    """A speedometer with its needle far to the right."""
    ticks = [line(56 + 31 * math.cos(a), 62 + 31 * math.sin(a), 56 + 35 * math.cos(a), 62 + 35 * math.sin(a), 7) for a in map(math.radians, (180, 225, 270))]
    needle = shape([(50, 58), (62, 66), (92, 28)], 2)
    return [(arc(56, 62, 48, 145, 395, 11), WHITE), (either(*ticks), WHITE), (either(needle, circle(56, 62, 11)), WHITE), (circle(56, 62, 4.5), DARK)]


def qualifying():
    """Pole position: the first place on the starting grid."""
    slot = path([(13, 74), (13, 12), (99, 12), (99, 74)], 12)
    one = shape([(48, 34), (66, 34), (66, 104), (48, 104), (48, 55), (36, 61), (36, 45)], 1.5)
    return [(slot, WHITE), (one, WHITE)]


def racecraft():
    """A checkered flag that waves a little."""
    wave = lambda x, y: y + 5 * math.sin((x - 24) / 80 * 2 * math.pi)
    xs = [24 + 80 * n / 24 for n in range(25)]
    band = lambda x1, x2, y1, y2: [(x, wave(x, y1)) for x in xs if x1 - .01 <= x <= x2 + .01] + [(x, wave(x, y2)) for x in reversed(xs) if x1 - .01 <= x <= x2 + .01]
    checks = [shape(band(24 + 20 * c, 44 + 20 * c, 12 + 18 * r, 30 + 18 * r)) for r in range(3) for c in range(4) if (r + c) % 2]
    flag = shape(band(24, 104, 12, 66), 3)
    return [(flag, WHITE), (both(either(*checks), shape(band(24, 104, 12, 66), -1.5)), DARK), (line(16, 8, 16, 104, 11), WHITE)]


def defending():
    """A shield, half in the light."""
    whole = shape(bend([((56, 8), None), ((102, 20), None), ((102, 52), (100, 88)), ((56, 106), (12, 88)), ((10, 52), None), ((10, 20), None)]))
    return [(whole, WHITE), (both(lambda px, py: whole(px, py) + 10, lambda px, py: 56 - px), DARK)]


def cleanliness():
    """A race report with nothing on it but a check mark."""
    sheet, clip = box(16, 16, 96, 108, 8), box(36, 5, 76, 27, 6)
    return [(sheet, WHITE), (lambda px, py: clip(px, py) - 5, DARK), (clip, WHITE), (path([(34, 68), (50, 84), (79, 49)], 12), DARK)]


def endurance():
    """An hourglass: a long race."""
    glass = bend([((22, 18), None), ((90, 18), (90, 42)), ((64, 56), (90, 70)), ((90, 94), None), ((22, 94), (22, 70)), ((48, 56), (22, 42))])
    whole = shape(glass)
    inner = lambda px, py: whole(px, py) + 8
    sand = either(both(lambda px, py: whole(px, py) + 14, lambda px, py: 33 - py), both(lambda px, py: whole(px, py) + 14, shape([(56, 70), (92, 98), (20, 98)])))
    return [(whole, WHITE), (inner, DARK), (either(sand, line(56, 52, 56, 74, 4)), WHITE), (either(box(12, 6, 100, 20, 6), box(12, 92, 100, 106, 6)), WHITE)]


def png(rows):
    part = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)) + part(b"IDAT", zlib.compress(b"".join(b"\0" + r for r in rows), 9)) + part(b"IEND", b"")


def draw(layers):
    rows = []
    for y in range(SIZE):
        row = bytearray()
        for x in range(SIZE):
            tone = cover = 0.0
            for far, colour in layers:
                # half in, half out where the edge runs through the middle of a dot
                a = min(1, max(0, 0.5 - far(x + .5, y + .5)))
                tone, cover = colour * a + tone * (1 - a), a + cover * (1 - a)
            v = round(tone / cover) if cover else 0
            row += bytes((v, v, v, round(cover * 255)))
        rows.append(bytes(row))
    return png(rows)


for make in (pace, qualifying, racecraft, defending, cleanliness, endurance):
    (OUT / f"stat-{make.__name__}.png").write_bytes(draw(make()))
