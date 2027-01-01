"""Natural ground, bark and leaves at every tile size: quiet colors in clusters of a few pixels.

The rules are in docs/guides/art-style.md, section 自然环境. A tile is a smooth field cut into a few
close tones by share of area, so no tone can crowd out the others, and specks too small to read as a
piece join the tone beside them. A finer tile has the same pieces with finer edges. No light is
painted in: what stands out here repeats on every block of a landscape."""
from collections import Counter

from PIL import Image

from pack_fields import chip, lit, noise, patch_noise, tile
from pack_palette import TILE, h, pick, ramp

SOIL = ramp("#6e543f", "#7b5f48", "#876a51", "#93765b", "#9f8266")
STONE = ramp("#727476", "#7c7e80", "#858789", "#8e9092", "#989a9c")
SAND = ramp("#af956a", "#b89d71", "#bfa477", "#c7ad80", "#ceb589")
WARM = ramp("#6f675f", "#7b726a", "#877d74", "#93897f", "#9f958b")  # gravel of a browner rock
BARK = ramp("#49392b", "#574535", "#65513e", "#725d48", "#7f6953")
TURF = ramp("#9a9a9a", "#a8a8a8", "#b4b4b4", "#c0c0c0", "#cdcdcd")  # gray: the client tints grass and leaves
LEAF = ramp("#747474", "#8c8c8c", "#a4a4a4", "#bababa", "#cecece")
PALE_LEAF, DARK_LEAF = ramp("#848484", "#9a9a9a", "#b0b0b0", "#c4c4c4", "#d6d6d6"), ramp("#646464", "#787878", "#8c8c8c", "#a0a0a0", "#b2b2b2")  # birch and pine
LEAF_SEEDS, BARK_SEEDS = (257, 144, 66, 68), (245, 161, 112, 130)  # layouts without a mark that shows as a grid
EVEN = (0.1, 0.24, 0.34, 0.22, 0.1)  # shares of a ramp, dark to light
FRINGE = (5, 4, 3, 4, 6, 5, 4, 3, 4, 5, 6, 5, 4, 3, 4, 5)  # how far grass hangs over a side, in design units


def quiet(colors, keep=0.66, contrast=0.72):
    """A ramp with less color and its tones closer together, around the same middle."""
    gray = [0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2] for c in colors]
    middle = sum(gray) / len(gray)
    return [tuple(round(max(0, min(255, middle + (g - middle) * contrast + (v - g) * keep))) for v in c[:3]) + (255,)
            for c, g in zip(colors, gray)]


def olive(colors):
    """Greens leaned toward olive: under the blue light of shade a cooler green turns teal."""
    out = []
    for r, g, b, a in colors:
        if g > max(r, b):
            r = round(r + 0.25 * (g - r))
            b = min(b, round(r * 0.85))
        out.append((r, g, b, a))
    return out


def _levels(field, shares):
    """Cuts a field (values by pixel) into tones that cover the given shares of the tile."""
    order = sorted(field, key=field.get)
    out, start, total = {}, 0.0, sum(shares)
    for tone, share in enumerate(shares):
        end = start + share / total * len(order)
        out.update(dict.fromkeys(order[round(start):round(end)], tone))
        start = end
    return out


def _joined(tones, size, least):
    """Pieces smaller than `least` pixels take the tone most common around them."""
    for _ in range(3):
        seen, small = set(), []
        for at in tones:
            if at in seen:
                continue
            piece, rim, todo = {at}, Counter(), [at]
            while todo:
                x, y = todo.pop()
                for near in ((x + 1) % size, y), ((x - 1) % size, y), (x, (y + 1) % size), (x, (y - 1) % size):
                    if tones[near] != tones[at]:
                        rim[tones[near]] += 1
                    elif near not in piece:
                        piece.add(near)
                        todo.append(near)
            seen |= piece
            if len(piece) < least and rim:
                small.append((piece, min(rim, key=lambda t: (-rim[t], abs(t - tones[at]), t))))
        for piece, tone in small:
            tones.update(dict.fromkeys(piece, tone))
        if not small:
            break
    return tones


def _level(values, size, reach=3):
    """Takes the mean around each spot (`reach` design units each way) off a field. A wide light or dark
    area in one tile shows as a grid across a field; what is left are pieces set against their neighbors."""
    r, rows = reach * size // TILE, range(size)
    wide = {(x, y): sum(values[(x + d) % size, y] for d in range(-r, r + 1)) for y in rows for x in rows}
    return {(x, y): values[x, y] - sum(wide[x, (y + d) % size] for d in range(-r, r + 1)) / (2 * r + 1) ** 2 for y in rows for x in rows}


def _pieces(x, y, seed, across, flat=1):
    """The tone of the piece under a spot, `across` pieces to a tile; `flat` 2 makes them twice as wide as high."""
    return chip(x, y, seed, TILE / across, flat)[0]


def clusters(size, colors, field, shares=EVEN, least=2):
    """A tile of `colors` from `field(x, y)` in design units; `least` is the smallest piece at 16 px."""
    k = TILE / size
    values = {(x, y): field((x + 0.5) * k, (y + 0.5) * k) for y in range(size) for x in range(size)}
    tones = _joined(_levels(_level(values, size), shares), size, least if size == TILE else least * size // TILE)
    img = Image.new("RGBA", (size, size))
    for at, tone in tones.items():
        img.putpixel(at, colors[tone])
    return img


def dirt(size, colors=SOIL, seed=204):
    """Crumbs of earth two to four pixels wide."""
    return clusters(size, colors, lambda x, y: _pieces(x, y, seed, 6) * 0.55 + noise(x, y, seed + 9, 16 / 11) * 0.45)


def stone(size, seed=8):
    """Broad flat pieces, wider than high."""
    return clusters(size, STONE, lambda x, y: _pieces(x, y, seed, 4, 2) * 0.6 + patch_noise(x, y, seed + 9, 16 / 6, 16 / 11) * 0.4,
                    (0.1, 0.24, 0.36, 0.22, 0.08), 3)


def sand(size, colors=SAND, seed=79):
    """Wide soft patches, most of them in the middle tone."""
    return clusters(size, colors, lambda x, y: _pieces(x, y, seed, 4, 2) * 0.45 + patch_noise(x, y, seed + 9, 16 / 7, 16 / 10) * 0.55,
                    (0.06, 0.2, 0.46, 0.2, 0.08), 3)


def turf(size, colors=TURF, seed=96):
    """Short grass from above: small tufts."""
    return clusters(size, colors, lambda x, y: _pieces(x, y, seed, 7) * 0.45 + patch_noise(x, y, seed + 9, 16 / 12, 16 / 9) * 0.55)


def fringe(size, top):
    """The turf tile `top` hanging over the upper edge of a block's side; clear below."""
    k, img = size // TILE, Image.new("RGBA", (size, size), (0, 0, 0, 0))
    for x in range(size):
        ragged = 0 if k == 1 else round((h(x // max(1, k // 2), 1, 10) - 0.5) * k)
        depth = FRINGE[x // k] * k + ragged
        for y in range(depth):
            c, shade = top.getpixel((x, y)), 0.86 if y >= depth - k else 1
            img.putpixel((x, y), (*(round(v * shade) for v in c[:3]), 255))
    return img


def gravel(size):
    """Packed stones, most gray and some of earth, each in one tone with a soft lower edge."""
    def color(xd, yd, x, y):
        tone, dx, dy, gap = chip(xd, yd, 71, 16 / 6)
        colors = WARM if tone > 0.7 else STONE
        v = 0.56 + (tone * 7 % 1 - 0.5) * 0.66
        return pick(colors, v - (0.3 if gap < 0.55 and lit(dx, dy, 1) < 0 else 0))
    return tile(size, color)


def bark(size, colors=None, seed=0):
    """Upright strips of uneven length with a few dark grooves; `seed` picks one of the layouts that tile well."""
    seed = BARK_SEEDS[seed % len(BARK_SEEDS)]
    colors = quiet(colors, 0.72, 0.7) if colors else BARK
    return clusters(size, colors, lambda x, y: _pieces(y, x, seed, 2, 4) * 0.5 + patch_noise(x, y, seed + 9, 16 / 12, 16 / 3) * 0.5,
                    (0.13, 0.25, 0.3, 0.22, 0.1), 3)


def leaves(size, colors=LEAF, seed=257, gap=0.08):
    """Bunches of leaves: each is lightest near its top and sinks into the shade of the next one below.
    Only the deepest spots between bunches are clear."""
    def field(xd, yd):
        x, y = xd + (noise(xd, yd, seed + 3, 2) - 0.5) * 1.6, yd + (noise(xd, yd, seed + 4, 2) - 0.5) * 1.6
        tone, _, dy, rim = chip(x, y, seed, 16 / 4)
        return min(rim, 1.5) * 0.24 - dy * 0.07 + tone * 0.2 + noise(xd, yd, seed + 5, 16 / 11) * 0.55
    clear = (0, 0, 0, 0)
    return clusters(size, [clear, *colors], field, (gap, 0.13, 0.25, 0.3, 0.16, 0.07))


def species(size, colors, seed, gap=0.08):
    """The leaves of one kind of tree; `seed` picks one of the layouts that tile well."""
    return leaves(size, colors, LEAF_SEEDS[seed % len(LEAF_SEEDS)], gap)


def ground(size):
    """The tiles that only this module draws, by texture name."""
    top = turf(size)
    return {"stone": stone(size), "dirt": dirt(size), "grass_top": top, "grass_side_overlay": fringe(size, top), "sand": sand(size),
            "gravel": gravel(size), "log_side": bark(size), "leaves": leaves(size)}
