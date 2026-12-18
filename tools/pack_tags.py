"""Group tags for conduits: a tag palette and the glyph textures of the tag plate.

A tag is instance state (an id stored with a block), never a block of its own, so
any number of tiers can carry any tag. The renderer draws the `tag_plate` part with
the glyph texture of the tag's glyph and multiplies the glyph by the tag's color.
Glyphs are white on a dark plate so the tint reads clearly; they are drawn in design
units inside the middle 4 x 4 square, which every conduit plate shows."""
from pack_canvas import Canvas
from pack_palette import RAMPS

HULL = RAMPS["hull"]
WHITE = (255, 255, 255, 255)
GLYPHS = 4
# Sixteen distinct, evenly spread hues; ids are glyph * 16 + color index + 1; id 0 means untagged and is never listed.
COLORS = (
    ("red", "#e8504a"), ("orange", "#f08a30"), ("amber", "#f5c030"), ("lime", "#a6d84a"),
    ("green", "#3cc470"), ("mint", "#4cd8b0"), ("cyan", "#38c8e8"), ("sky", "#4a98f0"),
    ("blue", "#4a64e0"), ("indigo", "#7a5ae0"), ("violet", "#a85ae8"), ("magenta", "#e050c8"),
    ("pink", "#f078a8"), ("brown", "#a8744a"), ("silver", "#b8c4d0"), ("white", "#f4f8ff"),
)
GLYPH_NAMES = ("disc", "bar", "triangle", "diamond")


def tag_glyph(size, glyph):
    """A dark plate with one white glyph (disc, bar, triangle or diamond) centered at 8, 8."""
    c = Canvas(size)
    c.rect(4, 4, 12, 12, HULL[0])
    c.rect(5, 5, 11, 11, HULL[1])
    if glyph == 0:
        c.poly([(8, 6), (9.5, 6.5), (10, 8), (9.5, 9.5), (8, 10), (6.5, 9.5), (6, 8), (6.5, 6.5)], WHITE)
    elif glyph == 1:
        c.rect(6, 7, 10, 9, WHITE)
    elif glyph == 2:
        c.poly([(8, 6), (10, 10), (6, 10)], WHITE)
    else:
        c.poly([(8, 6), (10, 8), (8, 10), (6, 8)], WHITE)
    return c.image()


def tag_plate_edge(size):
    c = Canvas(size)
    c.rect(4, 4, 12, 12, HULL[1])
    c.rect(4, 4, 12, 5, HULL[3])
    return c.image()


def tag_tiles(size=16):
    tiles = {f"tag_glyph_{g}": tag_glyph(size, g) for g in range(GLYPHS)}
    tiles["tag_plate_edge"] = tag_plate_edge(size)
    return tiles


def tags_json():
    """64 default tags, ids 1 to 64; a pack may list more, up to 65535 ids."""
    tags = []
    for glyph in range(GLYPHS):
        for i, (name, color) in enumerate(COLORS):
            tags.append({"id": glyph * 16 + i + 1, "name": f"{name}_{GLYPH_NAMES[glyph]}",
                         "color": color, "glyph": glyph})
    return {"format": 1, "glyphs": [f"tag_glyph_{g}" for g in range(GLYPHS)], "tags": tags}
