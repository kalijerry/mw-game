"""The surface patterns a table of blocks draws with, for the size of the tile.

`pattern_kit(16)` gives the small patterns of `pack_masonry` and `pack_terrain`, larger sizes the ones of
`pack_fine_masonry`. Both kits have the same functions, so a table never asks which one it holds."""
from types import SimpleNamespace

import pack_masonry
import pack_terrain
from pack_fine_masonry import FineMasonry
from pack_palette import TILE

MASONRY = ("bricks", "ashlar", "cobbles", "tiles", "smooth", "veined", "plate", "grate", "pillar", "chiseled", "cracked",
           "overgrown", "glass", "lamp", "glyph")
GROUND = ("bark", "boards", "cut_end", "leaf_tile", "stone")
SMALL = SimpleNamespace(size=TILE, **{n: getattr(pack_masonry, n) for n in MASONRY}, **{n: getattr(pack_terrain, n) for n in GROUND})


def pattern_kit(size):
    return SMALL if size == TILE else FineMasonry(size)
