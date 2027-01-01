"""Leaf clumps: the ragged round cards drawn on exposed leaf blocks near the player.

A clump covers 2x2 blocks, so its texture is twice the tile size and one texel is
as large in the world as on the leaf block behind it. Leaves are stamped back to
front inside an uneven disc: dark ones deep inside, lighter ones on the upper
rim. Tree species differ by leaf shape, spread and ramp. This module only knows
its species table; colors of tinted species are gray and tinted by the client.
"""
import math

from PIL import Image

from pack_nature import DARK_LEAF, LEAF, PALE_LEAF
from pack_palette import h, pick
from pack_biomes import LEAVES
from pack_groves import TREES

SPAN = 32  # design units across a clump, two blocks of 16
# name: (ramp, leaf half length, leaf half width, stamps)
TINTED = {
    "": (LEAF, 2.0, 1.25, 150),
    "_birch": (PALE_LEAF, 1.5, 1.2, 150),
    "_pine": (DARK_LEAF, 3.2, 0.72, 190),
    "_steam": (LEAF, 2.7, 1.6, 110),
}
OWN_COLOR = {**{n: colors for n, (colors, _) in LEAVES.items()}, **{n: spec[0] for n, spec in TREES.items()}}
COLORED = (2.0, 1.25, 150)


def _stamps(count, seed):
    """Leaf centers with depth 0 (back) to 1 (front), back ones first."""
    out = []
    for i in range(count):
        a = h(i, 0, seed) * math.tau
        rim = 11.2 + 1.7 * math.sin(a * 3 + h(1, 1, seed) * 6) + 1.1 * math.sin(a * 7 + h(2, 1, seed) * 6)
        r = math.sqrt(h(i, 1, seed)) * rim
        depth = i / count
        turn = a + (h(i, 2, seed) - 0.5) * 2.2  # leaves mostly point outward
        out.append((16 + r * math.cos(a), 16 + r * math.sin(a), turn, depth, h(i, 3, seed)))
    return out


def clump(size, ramp, length, width, count, seed):
    """One clump at `size` px per block; the image is 2 * size square."""
    px = size * 2
    img = Image.new("RGBA", (px, px), (0, 0, 0, 0))
    unit = SPAN / px
    for cx, cy, turn, depth, own in _stamps(count, seed):
        c, s = math.cos(turn), math.sin(turn)
        reach = length + 1
        x0, x1 = int((cx - reach) / unit), int((cx + reach) / unit) + 1
        y0, y1 = int((cy - reach) / unit), int((cy + reach) / unit) + 1
        for y in range(max(0, y0), min(px, y1)):
            for x in range(max(0, x0), min(px, x1)):
                dx, dy = (x + 0.5) * unit - cx, (y + 0.5) * unit - cy
                along, across = dx * c + dy * s, dy * c - dx * s
                if (along / length) ** 2 + (across / width) ** 2 > 1:
                    continue
                high = (16 - cy) / 16  # upper leaves catch the light
                v = 0.26 + depth * 0.34 + high * 0.1 + (own - 0.5) * 0.2
                img.putpixel((x, y), pick(ramp, v))
    return img


def foliage_tiles(size):
    out = {}
    for i, (name, spec) in enumerate(TINTED.items()):
        out[f"leaves{name}_clump"] = clump(size, *spec, 811 + i * 7)
    for i, (name, colors) in enumerate(OWN_COLOR.items()):
        out[f"leaves_{name}_clump"] = clump(size, colors, *COLORED, 851 + i * 7)
    return out


def add_finishes(blocks):
    """Marks grassy grounds as slope joining and gives every tree species its clump."""
    for name, block in blocks.items():
        if name == "grass" or name.startswith("biome_surface_"):
            block["joins_slope"] = True
    for name in TINTED:
        blocks["leaves" + name]["bushy"] = {"texture": f"leaves{name}_clump", "tint": "foliage"}
    for name in OWN_COLOR:
        blocks["leaves_" + name]["bushy"] = {"texture": f"leaves_{name}_clump"}
