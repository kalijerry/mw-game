"""Lava and the rocks that water turns it into. Lava is an opaque four-frame strip
(dark crust drifting over bright melt); volcanic glass is the hard rock made when water
meets a lava source; cooled basalt is the cobble-like rock made by flowing lava."""
import math

from PIL import Image

from pack_palette import TILE, h, new_tile, pick, ramp, vnoise_f

MELT = ramp("#8a1406", "#c4340c", "#eb5e1a", "#ff9e2e", "#ffe878")
CRUST = ramp("#160d0f", "#261616", "#3d221c", "#583124", "#7a442c")
GLASS = ramp("#0c0818", "#18102c", "#281c48", "#40306e", "#6a52a8")
BASALT = ramp("#1c1a1e", "#2b292e", "#3c3a40", "#514f56", "#6a6872")

_COOLED = [
    "0332210333202210", "0221100221101100", "0000000000000332", "3210332210332210",
    "2100221100221100", "0003320000000000", "0332210332210332", "0221100221100221",
    "0000000000000110", "0332033221033200", "3221022100022103", "2110000000000002",
    "0000033321033200", "0321022110022110", "0210000000000000", "0000022103321021",
]
_OBSIDIAN = [
    "1112110112321111", "1123111123421110", "1231110123111111", "1111011111112311",
    "0111111231111241", "1111232111101111", "1123421111111121", "1112111111231111",
    "1111110112341110", "1231111111211111", "1111123111110111", "0111112311111123",
    "1112111111111242", "1123211011231111", "1111111112311110", "1011111111111111",
]


def lava_frames(frames=4, size=TILE):
    """Crisp molten orange-gold lava with dark floating crust islands drifting across frames."""
    img = new_tile(size * frames) if size == TILE else Image.new("RGBA", (size, size * frames), (0, 0, 0, 0))
    k = TILE / size
    for f in range(frames):
        shift = (f * TILE) / frames
        for y in range(size):
            for x in range(size):
                xd, yd = (x + 0.5) * k - 0.5, (y + 0.5) * k - 0.5
                sx, sy = (xd + shift) % TILE, (yd + shift * 0.5) % TILE
                flow = vnoise_f(sx, sy, 861, 8)
                eddy = vnoise_f(xd, (yd + shift) % TILE, 862, 4)
                vein = 0.5 + 0.5 * math.sin((sx * 0.785398) + math.cos(sy * 0.785398))
                v = 0.48 * flow + 0.34 * eddy + 0.18 * vein
                if v < 0.28:
                    px = pick(CRUST, v * 2.8)
                elif v < 0.34:
                    px = MELT[0]
                elif v > 0.72:
                    px = MELT[4]
                else:
                    px = pick(MELT, 0.28 + (v - 0.34) * 1.9)
                img.putpixel((x, f * size + y), px[:3] + (255,))
    return img


def volcanic_glass():
    """Deep glossy obsidian with crisp conchoidal sheen streaks and subtle violet glints."""
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            px = GLASS[int(_OBSIDIAN[y][x])]
            if h(x, y, 872) > 0.975:
                px = (206, 158, 255, 255)
            img.putpixel((x, y), px)
    return img


def cooled_basalt():
    """Cracked interlocking polygonal dark volcanic basalt chunks."""
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            img.putpixel((x, y), BASALT[int(_COOLED[y][x])])
    return img


def fluid_tiles():
    return {"volcanic_glass": volcanic_glass(), "cooled_basalt": cooled_basalt()}


def fluid_blocks():
    return {
        "lava": {"model": "faces", "render": "opaque", "animation": "lava", "faces": {"all": "lava"},
                 "light": {"level": 15, "color": "#ff8a3a"}},
        "volcanic_glass": {"model": "faces", "faces": {"all": "volcanic_glass"}},
        "cooled_basalt": {"model": "faces", "faces": {"all": "cooled_basalt"}},
    }
