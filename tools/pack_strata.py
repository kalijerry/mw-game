"""Sedimentary strata cubes: limestone, sandstone, permafrost, silt and moss stone.

Deterministic 16x16 pixel-art rock layers; ramps are written as hex lists."""
from pack_palette import RAMPS, TILE, h, new_tile, pick
from pack_terrain import stone


def _ramp(*codes):
    return [tuple(int(c[i:i + 2], 16) for i in (1, 3, 5)) + (255,) for c in codes]


LIME = _ramp("#8a8068", "#b0a688", "#cfc6a4", "#e6dfc0", "#f4efd8")
SAND = _ramp("#9c7a4c", "#b8935a", "#d2ac6c", "#e4c486", "#f0d8a2")
FROZEN = _ramp("#3a4452", "#505e70", "#68788c", "#8496a8", "#a8bacb")
SILT = _ramp("#2a2622", "#3a342e", "#4e463e", "#625a50", "#7a7064")

_LIME = [
    "3343332233332233", "2222221122222221", "1122233333221122", "2222222222222222",
    "2221122333222221", "3333222222222233", "1122222112222222", "2222333322221122",
    "2222222222222222", "1112222223333221", "2222221122222222", "3332222222222233",
    "2222211222222222", "2222333332211222", "1122222222222221", "2222222211222222",
]
_SAND_STONE = [
    "3444333444333443", "3333333333333333", "1122112211221122", "3332233332233332",
    "2222222222222222", "1122222222222211", "2333322223332222", "2222211122222222",
    "1222222222222212", "2222333222222222", "2211222222112222", "3322222222222233",
    "2222222112222222", "1122222222222112", "2222233322222222", "2221122222222221",
]
_FROZEN = [
    "2322122343221222", "1223322122222212", "2211223222112232", "2222122222222422",
    "3222221223322212", "2124222212222221", "2222221222212222", "1222233222222322",
    "2221122222112222", "2322222422222212", "2222122222222222", "1222221123322122",
    "2242222222222222", "2222221222212232", "1222332222222212", "2212222212222422",
]
_SILT = [
    "2322221222322222", "2222122222222122", "1222222322222221", "2222222222112222",
    "2212222222222322", "2322221222222222", "2222222221222212", "2221122222222222",
    "2222222232221222", "1222322222222221", "2222222122222222", "2221222222322212",
    "2322222222222222", "2222221122222122", "2212222222222222", "2222322221222232",
]
_MOSS = [
    "3432343223432343", "2321232112321232", "12101220.1210121", ".10..10...10..1.",
    "..0...0........0", ".........121....", "...232...010....", "..12310...0.....",
    "...010..........", "......232.......", ".....1210...121.", "......0.....010.",
    ".............0..", ".232............", ".120...121......", "..0....010......",
]


def _paint(rows, pal):
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            img.putpixel((x, y), pal[int(rows[y][x])])
    return img


def limestone():
    """Pale warm-cream layered sedimentary limestone with subtle fossil flecks."""
    img = _paint(_LIME, LIME)
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, 604) > 0.988:
                img.putpixel((x, y), LIME[0])
    return img


def sandstone():
    """Smooth carved desert top band over delicately layered sandstone body."""
    return _paint(_SAND_STONE, SAND)


def permafrost():
    """Frozen blue-slate stone with frost fracture seams and bright ice flecks."""
    img = _paint(_FROZEN, FROZEN)
    for y in range(TILE):
        for x in range(TILE):
            if _FROZEN[y][x] == "4":
                img.putpixel((x, y), RAMPS["snow"][3])
    return img


def silt():
    """Fine dark layered river silt with quiet mineral specks."""
    img = _paint(_SILT, SILT)
    for y in range(TILE):
        for x in range(TILE):
            if h(x, y, 611) > 0.955:
                img.putpixel((x, y), pick(SILT, 0.72 + h(x, y, 612) * 0.28))
    return img


def moss_stone():
    """Layered stone draped with organic cascading moss clusters."""
    img = stone(613)
    leaf = RAMPS["leaf"]
    for y in range(TILE):
        for x in range(TILE):
            ch = _MOSS[y][x]
            if ch != ".":
                img.putpixel((x, y), leaf[int(ch)])
    return img


def strata_tiles():
    return {"limestone": limestone(), "sandstone": sandstone(), "permafrost": permafrost(),
            "silt": silt(), "moss_stone": moss_stone()}
