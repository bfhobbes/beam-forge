"""Generates Beam Forge's built-in art SVGs (sizes in mm, Y down as SVG).

Run from the repo root: python crates/bf-core/art/generate.py crates/bf-core/art
"""
import math
import os
import sys

OUT = sys.argv[1]


def f(v):
    s = f"{v:.3f}".rstrip("0").rstrip(".")
    return "0" if s == "-0" else s


def poly(points, closed=True):
    d = "M" + " L".join(f"{f(x)} {f(y)}" for x, y in points)
    return d + (" Z" if closed else "")


def circle(cx, cy, r):
    k = 0.5522847498 * r
    return (
        f"M{f(cx + r)} {f(cy)} "
        f"C{f(cx + r)} {f(cy + k)} {f(cx + k)} {f(cy + r)} {f(cx)} {f(cy + r)} "
        f"C{f(cx - k)} {f(cy + r)} {f(cx - r)} {f(cy + k)} {f(cx - r)} {f(cy)} "
        f"C{f(cx - r)} {f(cy - k)} {f(cx - k)} {f(cy - r)} {f(cx)} {f(cy - r)} "
        f"C{f(cx + k)} {f(cy - r)} {f(cx + r)} {f(cy - k)} {f(cx + r)} {f(cy)} Z"
    )


def round_rect(x, y, w, h, r):
    k = 0.5522847498 * r
    return (
        f"M{f(x + r)} {f(y)} L{f(x + w - r)} {f(y)} "
        f"C{f(x + w - r + k)} {f(y)} {f(x + w)} {f(y + r - k)} {f(x + w)} {f(y + r)} "
        f"L{f(x + w)} {f(y + h - r)} "
        f"C{f(x + w)} {f(y + h - r + k)} {f(x + w - r + k)} {f(y + h)} {f(x + w - r)} {f(y + h)} "
        f"L{f(x + r)} {f(y + h)} "
        f"C{f(x + r - k)} {f(y + h)} {f(x)} {f(y + h - r + k)} {f(x)} {f(y + h - r)} "
        f"L{f(x)} {f(y + r)} "
        f"C{f(x)} {f(y + r - k)} {f(x + r - k)} {f(y)} {f(x + r)} {f(y)} Z"
    )


def regular(n, cx, cy, r, inner=None, start=-90):
    pts = []
    count = n * 2 if inner else n
    for i in range(count):
        a = math.radians(start + 360 * i / count)
        rr = r if (not inner or i % 2 == 0) else inner
        pts.append((cx + rr * math.cos(a), cy + rr * math.sin(a)))
    return poly(pts)


def svg(name, w, h, *paths):
    body = "\n".join(
        f'  <path d="{d}" fill="none" stroke="#000000" stroke-width="0.2"/>' for d in paths
    )
    text = (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{f(w)}mm" height="{f(h)}mm" '
        f'viewBox="0 0 {f(w)} {f(h)}">\n{body}\n</svg>\n'
    )
    os.makedirs(os.path.join(OUT, CAT), exist_ok=True)
    with open(os.path.join(OUT, CAT, name + ".svg"), "w", newline="\n") as fh:
        fh.write(text)


CAT = "shapes"
svg("square", 20, 20, poly([(0, 0), (20, 0), (20, 20), (0, 20)]))
svg("rectangle", 30, 20, poly([(0, 0), (30, 0), (30, 20), (0, 20)]))
svg("rounded-rectangle", 30, 20, round_rect(0, 0, 30, 20, 4))
svg("circle", 20, 20, circle(10, 10, 10))
svg("oval", 30, 20,
    "M30 10 C30 15.523 23.284 20 15 20 C6.716 20 0 15.523 0 10 "
    "C0 4.477 6.716 0 15 0 C23.284 0 30 4.477 30 10 Z")
svg("triangle", 20, 17.321, poly([(10, 0), (20, 17.321), (0, 17.321)]))
svg("diamond", 16, 20, poly([(8, 0), (16, 10), (8, 20), (0, 10)]))
svg("pentagon", 20, 19.021,
    regular(5, 10, 10.515, 10.515, start=-90))
svg("hexagon", 20, 17.321, regular(6, 10, 8.660, 10, start=0))
svg("octagon", 20, 20, regular(8, 10, 10, 10 / math.cos(math.pi / 8), start=22.5))
svg("star", 20, 19.021, regular(5, 10, 10.515, 10.515, inner=4.0, start=-90))
svg("heart", 20, 18,
    "M10 18 C10 18 0 11.5 0 5.5 C0 2.4 2.4 0 5.4 0 C7.4 0 9.1 1.1 10 2.7 "
    "C10.9 1.1 12.6 0 14.6 0 C17.6 0 20 2.4 20 5.5 C20 11.5 10 18 10 18 Z")

CAT = "arrows"
svg("arrow-right", 30, 16, poly([(0, 5), (18, 5), (18, 0), (30, 8), (18, 16), (18, 11), (0, 11)]))
svg("arrow-left", 30, 16, poly([(30, 5), (12, 5), (12, 0), (0, 8), (12, 16), (12, 11), (30, 11)]))
svg("arrow-up", 16, 30, poly([(5, 30), (5, 12), (0, 12), (8, 0), (16, 12), (11, 12), (11, 30)]))
svg("double-arrow", 36, 16,
    poly([(0, 8), (10, 0), (10, 5), (26, 5), (26, 0), (36, 8), (26, 16), (26, 11), (10, 11), (10, 16)]))
svg("chevron", 14, 20, poly([(0, 0), (6, 0), (14, 10), (6, 20), (0, 20), (8, 10)]))
svg("curved-arrow", 30, 22,
    "M2 22 L2 14 C2 7.373 7.373 2 14 2 L20 2 L20 0 L30 6 L20 12 L20 10 L14 10 "
    "C11.791 10 10 11.791 10 14 L10 22 Z")

CAT = "frames"
svg("double-frame", 60, 40,
    poly([(0, 0), (60, 0), (60, 40), (0, 40)]),
    poly([(3, 3), (57, 3), (57, 37), (3, 37)]))
svg("rounded-frame", 60, 40, round_rect(0, 0, 60, 40, 6), round_rect(3, 3, 54, 34, 4))
svg("ring", 40, 40, circle(20, 20, 20), circle(20, 20, 16))
svg("oval-frame", 60, 40,
    "M60 20 C60 31.046 46.569 40 30 40 C13.431 40 0 31.046 0 20 "
    "C0 8.954 13.431 0 30 0 C46.569 0 60 8.954 60 20 Z",
    "M57 20 C57 29.389 44.912 37 30 37 C15.088 37 3 29.389 3 20 "
    "C3 10.611 15.088 3 30 3 C44.912 3 57 10.611 57 20 Z")


def scallop_frame(w, h, r):
    # Semicircular bumps around a rectangle, then an inner rectangle.
    k = 0.5522847498 * r
    nx, ny = round(w / (2 * r)), round(h / (2 * r))
    sx, sy = w / nx, h / ny
    d = [f"M0 0"]
    for i in range(nx):  # top edge, bumps up (y negative)
        x0, x1 = i * sx, (i + 1) * sx
        m = (x0 + x1) / 2
        d.append(f"C{f(x0)} {f(-k)} {f(m - k)} {f(-sx / 2)} {f(m)} {f(-sx / 2)} "
                 f"C{f(m + k)} {f(-sx / 2)} {f(x1)} {f(-k)} {f(x1)} 0")
    for i in range(ny):  # right edge
        y0, y1 = i * sy, (i + 1) * sy
        m = (y0 + y1) / 2
        d.append(f"C{f(w + k)} {f(y0)} {f(w + sy / 2)} {f(m - k)} {f(w + sy / 2)} {f(m)} "
                 f"C{f(w + sy / 2)} {f(m + k)} {f(w + k)} {f(y1)} {f(w)} {f(y1)}")
    for i in range(nx):  # bottom edge, right to left
        x0, x1 = w - i * sx, w - (i + 1) * sx
        m = (x0 + x1) / 2
        d.append(f"C{f(x0)} {f(h + k)} {f(m + k)} {f(h + sx / 2)} {f(m)} {f(h + sx / 2)} "
                 f"C{f(m - k)} {f(h + sx / 2)} {f(x1)} {f(h + k)} {f(x1)} {f(h)}")
    for i in range(ny):  # left edge, bottom to top
        y0, y1 = h - i * sy, h - (i + 1) * sy
        m = (y0 + y1) / 2
        d.append(f"C{f(-k)} {f(y0)} {f(-sy / 2)} {f(m + k)} {f(-sy / 2)} {f(m)} "
                 f"C{f(-sy / 2)} {f(m - k)} {f(-k)} {f(y1)} 0 {f(y1)}")
    return " ".join(d) + " Z"


# Shift so nothing sits at negative coordinates: bumps reach 4 mm out.
def shifted(d, dx, dy):
    out, nums = [], d.replace("M", " M ").replace("C", " C ").replace("L", " L ").replace("Z", " Z ").split()
    coord = 0
    for tok in nums:
        if tok in "MCLZ":
            out.append(tok)
            coord = 0
        else:
            v = float(tok) + (dx if coord % 2 == 0 else dy)
            out.append(f(v))
            coord += 1
    return " ".join(out).replace("M ", "M").replace("C ", "C").replace("L ", "L")


svg("scalloped-frame", 68, 48,
    shifted(scallop_frame(60, 40, 4), 4, 4),
    poly([(8, 8), (60, 8), (60, 40), (8, 40)]))


def stitched(w, h, inset, dash, gap):
    paths = [poly([(0, 0), (w, 0), (w, h), (0, h)])]
    x0, y0, x1, y1 = inset, inset, w - inset, h - inset
    for a, b, horizontal, fixed in [(x0, x1, True, y0), (x0, x1, True, y1), (y0, y1, False, x0), (y0, y1, False, x1)]:
        length = b - a
        n = int((length + gap) // (dash + gap))
        spare = length - (n * dash + (n - 1) * gap)
        p = a + spare / 2
        for _ in range(n):
            if horizontal:
                paths.append(poly([(p, fixed), (p + dash, fixed)], closed=False))
            else:
                paths.append(poly([(fixed, p), (fixed, p + dash)], closed=False))
            p += dash + gap
    return paths


svg("stitched-border", 60, 40, *stitched(60, 40, 3, 3, 2))

CAT = "icons"
svg("house", 20, 20, poly([(10, 0), (20, 9), (17, 9), (17, 20), (12, 20), (12, 13), (8, 13), (8, 20), (3, 20), (3, 9), (0, 9)]))
svg("paw-print", 20, 20,
    "M10 9 C14 9 17 13 17 16 C17 18.5 15 19.5 13 19 C11.8 18.7 11 18 10 18 "
    "C9 18 8.2 18.7 7 19 C5 19.5 3 18.5 3 16 C3 13 6 9 10 9 Z",
    circle(2.2, 8.5, 2.2), circle(17.8, 8.5, 2.2), circle(6.5, 3.2, 2.4), circle(13.5, 3.2, 2.4))
svg("crescent-moon", 18, 20,
    "M12 0 C6 0.5 0 4.8 0 10 C0 15.523 4.477 20 10 20 C13.6 20 16.4 18.4 18 16 "
    "C11.5 16.6 6.5 13 6.5 8 C6.5 4.5 8.6 1.6 12 0 Z")


def sun():
    paths = [circle(12, 12, 5.5)]
    for i in range(8):
        a = math.radians(i * 45)
        c, s = math.cos(a), math.sin(a)
        w = math.radians(10)
        tip = (12 + 12 * c, 12 + 12 * s)
        b1 = (12 + 7.5 * math.cos(a - w), 12 + 7.5 * math.sin(a - w))
        b2 = (12 + 7.5 * math.cos(a + w), 12 + 7.5 * math.sin(a + w))
        paths.append(poly([b1, tip, b2]))
    return paths


svg("sun", 24, 24, *sun())
svg("lightning-bolt", 14, 22, poly([(9, 0), (0, 13), (6, 13), (4, 22), (14, 8), (8, 8), (11, 0)]))
svg("leaf", 20, 20,
    "M1 19 C1 9 7 1 19 1 C19 13 11 19 1 19 Z",
    "M1 19 C6 14 10 10 15 5", )
svg("check-mark", 20, 16, poly([(0, 9), (3, 6), (7, 10), (17, 0), (20, 3), (7, 16)]))
svg("cross", 18, 18, poly([(3, 0), (9, 6), (15, 0), (18, 3), (12, 9), (18, 15), (15, 18), (9, 12), (3, 18), (0, 15), (6, 9), (0, 3)]))
svg("music-note", 16, 22,
    "M6 2 L16 0 L16 15 C16 17 14.3 18.5 12.3 18.5 C10.3 18.5 9 17.3 9 15.8 "
    "C9 14 10.7 12.8 12.7 12.8 C13.2 12.8 13.6 12.9 14 13 L14 5 L8 6.2 L8 19 "
    "C8 20.8 6.3 22 4.3 22 C2.3 22 1 20.8 1 19.3 C1 17.5 2.7 16.3 4.7 16.3 "
    "C5.2 16.3 5.6 16.4 6 16.5 Z")
