#!/usr/bin/env python3
"""Génère l'icône Bastion : carré terracotta arrondi, glyphe « Rule ».

L'icône reprend le glyphe Material `rule` (deux lignes, une coche et une
croix), utilisé pour Fail2Ban dans l'interface. Elle remplace le monogramme
« B » sur bouclier de la version 0.4.2.

Produit :
  assets/icon.png      (512×512, PNG)
  assets/icon64.png    (64×64, PNG)
  assets/icon64.rgba   (64×64, RGBA brut pour l'icône de fenêtre egui)
  assets/bastionIcon.svg (vectoriel, pour le lanceur et l'AppImage)

Aucune dépendance externe : PNG encodé à la main (zlib + CRC), tracé
géométrique et anticrénelage par suréchantillonnage.
"""

import math
import os
import struct
import zlib

SIZE = 512
SS = 4  # suréchantillonnage 4×4 par pixel

# Palette de l'application (terracotta de bastionIcon.svg).
BG_TOP = (0xC8, 0x6A, 0x4B)
BG_BOTTOM = (0xA9, 0x4A, 0x2B)
FG = (0xFB, 0xED, 0xE6)
RADIUS = 116

# Géométrie du glyphe Material « rule », mesurée dans la police Material
# Icons puis centrée et agrandie pour rester lisible à 32 px.
SCALE = 1.25
GLYPH_CX = 138.5
GLYPH_CY = 137.0
STROKE = 21.0 * SCALE

OUT_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")


def gx(x):
    return SIZE / 2 + (x - GLYPH_CX) * SCALE


def gy(y):
    return SIZE / 2 + (y - GLYPH_CY) * SCALE


BARS = [
    (gx(32), gy(85), gx(126), gy(105)),
    (gx(32), gy(170), gx(126), gy(190)),
]
CHECK = [(gx(162), gy(78)), (gx(186), gy(122)), (gx(241), gy(59))]
X_SEGMENTS = [
    ((gx(163), gy(142)), (gx(218), gy(222))),
    ((gx(218), gy(142)), (gx(163), gy(222))),
]


def in_rounded_rect(x, y, r):
    """Carré arrondi plein cadre (r = rayon des coins)."""
    h = SIZE / 2
    dx = abs(x - h)
    dy = abs(y - h)
    if dx <= h - r or dy <= h - r:
        return dx <= h and dy <= h
    qx = dx - (h - r)
    qy = dy - (h - r)
    return qx * qx + qy * qy <= r * r


def cross(a, b):
    return a[0] * b[1] - a[1] * b[0]


def dist(a, b):
    return math.hypot(a[0] - b[0], a[1] - b[1])


def unit(a, b):
    dx = b[0] - a[0]
    dy = b[1] - a[1]
    n = math.hypot(dx, dy) or 1.0
    return (dx / n, dy / n)


def stroke_polyline(points, width):
    """Contour d'une polyligne épaisse, joints en onglet, extrémités droites."""
    hw = width / 2
    dirs = [unit(points[i], points[i + 1]) for i in range(len(points) - 1)]
    normals = [(-d[1], d[0]) for d in dirs]
    left = []
    right = []
    for i, p in enumerate(points):
        if i == 0:
            n = normals[0]
            left.append((p[0] + n[0] * hw, p[1] + n[1] * hw))
            right.append((p[0] - n[0] * hw, p[1] - n[1] * hw))
        elif i == len(points) - 1:
            n = normals[-1]
            left.append((p[0] + n[0] * hw, p[1] + n[1] * hw))
            right.append((p[0] - n[0] * hw, p[1] - n[1] * hw))
        else:
            n1 = normals[i - 1]
            n2 = normals[i]
            d1 = dirs[i - 1]
            d2 = dirs[i]
            den = cross(d1, d2)
            for side, target in ((1, left), (-1, right)):
                a = (p[0] + n1[0] * hw * side, p[1] + n1[1] * hw * side)
                b = (p[0] + n2[0] * hw * side, p[1] + n2[1] * hw * side)
                if abs(den) < 1e-9:
                    target.append(a)
                    continue
                t = cross((b[0] - a[0], b[1] - a[1]), d2) / den
                q = (a[0] + d1[0] * t, a[1] + d1[1] * t)
                # Limite de miter : évite une pointe démesurée sur angle aigu.
                if dist(q, p) > hw * 2.6:
                    q = a
                target.append(q)
    return left + right[::-1]


def segment_quad(a, b, width):
    hw = width / 2
    d = unit(a, b)
    n = (-d[1], d[0])
    return [
        (a[0] + n[0] * hw, a[1] + n[1] * hw),
        (b[0] + n[0] * hw, b[1] + n[1] * hw),
        (b[0] - n[0] * hw, b[1] - n[1] * hw),
        (a[0] - n[0] * hw, a[1] - n[1] * hw),
    ]


CHECK_POLY = stroke_polyline(CHECK, STROKE)
X_POLYS = [segment_quad(a, b, STROKE) for a, b in X_SEGMENTS]


def point_in_poly(x, y, pts):
    inside = False
    j = len(pts) - 1
    for i, (xi, yi) in enumerate(pts):
        xj, yj = pts[j]
        if ((yi > y) != (yj > y)) and (
            x < (xj - xi) * (y - yi) / (yj - yi + 1e-12) + xi
        ):
            inside = not inside
        j = i
    return inside


def glyph_at(x, y):
    for x0, y0, x1, y1 in BARS:
        if x0 <= x <= x1 and y0 <= y <= y1:
            return True
    if point_in_poly(x, y, CHECK_POLY):
        return True
    return any(point_in_poly(x, y, poly) for poly in X_POLYS)


def render():
    n = SS * SS
    buf = bytearray()
    for py in range(SIZE):
        for px in range(SIZE):
            r = g = b = a = 0
            cover = 0
            for sy in range(SS):
                for sx in range(SS):
                    x = px + (sx + 0.5) / SS
                    y = py + (sy + 0.5) / SS
                    if not in_rounded_rect(x, y, RADIUS):
                        continue
                    t = y / SIZE
                    cr = int(BG_TOP[0] + (BG_BOTTOM[0] - BG_TOP[0]) * t)
                    cg = int(BG_TOP[1] + (BG_BOTTOM[1] - BG_TOP[1]) * t)
                    cb = int(BG_TOP[2] + (BG_BOTTOM[2] - BG_TOP[2]) * t)
                    if glyph_at(x, y):
                        cr, cg, cb = FG
                    r += cr
                    g += cg
                    b += cb
                    a += 255
                    cover += 1
            if cover:
                buf += bytes((r // cover, g // cover, b // cover, a // n))
            else:
                buf += b"\x00\x00\x00\x00"
    return bytes(buf)


def write_png(path, size, rgba):
    raw = b""
    stride = size * 4
    for y in range(size):
        raw += b"\x00" + rgba[y * stride : (y + 1) * stride]

    def chunk(tag, data):
        c = struct.pack(">I", len(data)) + tag + data
        c += struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        return c

    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", ihdr)
    png += chunk(b"IDAT", zlib.compress(raw, 9))
    png += chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)


def downsample(rgba, src, dst):
    out = bytearray()
    ratio = src / dst
    for y in range(dst):
        for x in range(dst):
            r = g = b = a = 0
            n = 0
            for sy in range(int(y * ratio), int((y + 1) * ratio)):
                for sx in range(int(x * ratio), int((x + 1) * ratio)):
                    i = (sy * src + sx) * 4
                    r += rgba[i]
                    g += rgba[i + 1]
                    b += rgba[i + 2]
                    a += rgba[i + 3]
                    n += 1
            out += bytes((r // n, g // n, b // n, a // n))
    return bytes(out)


def write_svg(path):
    def rect(x0, y0, x1, y1):
        return (
            f'<rect x="{x0:.2f}" y="{y0:.2f}" width="{x1 - x0:.2f}" '
            f'height="{y1 - y0:.2f}" fill="#FBEDE6"/>'
        )

    check = " ".join(f"{x:.2f},{y:.2f}" for x, y in CHECK)
    x1 = " ".join(f"{x:.2f},{y:.2f}" for x, y in X_SEGMENTS[0])
    x2 = " ".join(f"{x:.2f},{y:.2f}" for x, y in X_SEGMENTS[1])
    bars = "\n    ".join(rect(*bar) for bar in BARS)
    svg = f'''<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#C86A4B"/>
      <stop offset="1" stop-color="#A94A2B"/>
    </linearGradient>
  </defs>
  <title>Bastion</title>
  <rect x="0" y="0" width="512" height="512" rx="{RADIUS}" fill="url(#bg)"/>
  <g>
    {bars}
    <polyline points="{check}" fill="none" stroke="#FBEDE6"
              stroke-width="{STROKE:.2f}" stroke-linecap="butt"
              stroke-linejoin="miter"/>
    <polyline points="{x1}" fill="none" stroke="#FBEDE6"
              stroke-width="{STROKE:.2f}" stroke-linecap="butt"/>
    <polyline points="{x2}" fill="none" stroke="#FBEDE6"
              stroke-width="{STROKE:.2f}" stroke-linecap="butt"/>
  </g>
</svg>
'''
    with open(path, "w", encoding="utf-8") as f:
        f.write(svg)


def main():
    print("Rendu de l'icône %d×%d…" % (SIZE, SIZE))
    rgba = render()
    os.makedirs(OUT_DIR, exist_ok=True)

    png_path = os.path.join(OUT_DIR, "icon.png")
    write_png(png_path, SIZE, rgba)
    print("→ %s" % png_path)

    icon64 = downsample(rgba, SIZE, 64)
    write_png(os.path.join(OUT_DIR, "icon64.png"), 64, icon64)
    rgba_path = os.path.join(OUT_DIR, "icon64.rgba")
    with open(rgba_path, "wb") as f:
        f.write(icon64)
    print("→ %s" % rgba_path)

    svg_path = os.path.join(OUT_DIR, "bastionIcon.svg")
    write_svg(svg_path)
    print("→ %s" % svg_path)


if __name__ == "__main__":
    main()
