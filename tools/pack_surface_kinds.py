"""Surface kinds: turn a finished color tile into its surface map.

A surface map has the size of its tile and four linear channels: R smoothness, G metal
(0 or 255), B glow mask, A height, where 255 is the block's face and the full range is a
quarter block. Heights come in flat steps on the drawn pixels, never as smooth noise, and
never reach 0, so tools that clear fully transparent pixels keep the other channels.
Every kind is a function `tile -> map`; `pack_surface_rules` says which tile takes which."""
from PIL import Image

from pack_palette import RAMPS
from pack_palette import h as hash01

FACE = 255
SHELL_DARK = {c[:3] for c in RAMPS["hull"][:3]}
GLASS_EDGE = {c[:3] for c in RAMPS["hull"][:4]}
SIGNS = {c[:3] for name in ("glow", "amber", "teal", "violet", "tubegreen", "crystal", "water", "frost", "sulfur", "gold", "copper", "vine")
         for c in RAMPS[name][1:]} | {c[:3] for name in ("snow", "quartz", "pearl", "glass", "leaf", "tin", "zinc") for c in RAMPS[name][3:]}


def lum(p):
    return p[0] * 0.299 + p[1] * 0.587 + p[2] * 0.114


class Art:
    """A tile as rows of brightness; `None` marks holes."""

    def __init__(self, tile):
        self.tile = tile.convert("RGBA")
        self.w, self.h = tile.size
        px = self.px = self.tile.load()
        self.light = [[lum(px[x, y]) if px[x, y][3] > 0 else None for x in range(self.w)] for y in range(self.h)]
        self.sorted = sorted(v for row in self.light for v in row if v is not None) or [0]
        cut = len(self.sorted) // 20
        self.low, self.high = self.sorted[cut], self.sorted[-1 - cut]

    def rank(self, count):
        """Brightness as `count` flat steps in 0..1; a lone pixel joins its closest neighbor's step."""
        span = max(self.high - self.low, 1)
        raw = [[None if v is None else round(max(0, min(1, (v - self.low) / span)) * (count - 1)) for v in row] for row in self.light]
        out = [row[:] for row in raw]
        for y in range(self.h):
            for x in range(self.w):
                near = [raw[(y + b) % self.h][(x + a) % self.w] for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))]
                near = [n for n in near if n is not None]
                if raw[y][x] is not None and near and raw[y][x] not in near:
                    out[y][x] = min(near, key=lambda n: (abs(n - raw[y][x]), n))
        return [[None if v is None else v / (count - 1) for v in row] for row in out]

    def paint(self, pixel):
        """`pixel(x, y)` returns the four channels of an opaque pixel."""
        out = Image.new("RGBA", (self.w, self.h), (0, 0, 0, FACE))
        px = out.load()
        for y in range(self.h):
            for x in range(self.w):
                if self.light[y][x] is not None:
                    r, g, b, a = pixel(x, y)
                    px[x, y] = tuple(max(0, min(255, round(v))) for v in (r, g, b)) + (max(1, min(255, round(a))),)
        return out


def flat(smooth, metal=0):
    return lambda tile: Art(tile).paint(lambda x, y: (smooth, metal, 0, FACE))


def patches(cells, w, h):
    """Connected groups of `cells`, across the tile's edges, in reading order of their first pixel."""
    left, out = set(cells), []
    for start in sorted(left, key=lambda at: (at[1], at[0])):
        if start not in left:
            continue
        left.remove(start)
        group = [start]
        for x, y in group:  # grows while it is walked
            for at in ((x + 1) % w, y), ((x - 1) % w, y), (x, (y + 1) % h), (x, (y - 1) % h):
                if at in left:
                    left.remove(at)
                    group.append(at)
        out.append(group)
    return out


def _fleck(x, y, art, rate, seed=907):
    """Whether a drawn pixel is one of the few that glint: mica, ice crystals, wet sand grains."""
    k = art.w // 16 if art.w <= 32 else 1
    return hash01(x // k, y // k, seed) < rate


def grain(depth, smooth, steps=4, wet=0, fleck=0.0):
    """Loose or rough ground: lighter pixels stand higher. `wet` is the smoothness of the lowest step.
    A tile painted in nearly one tone gets nearly no relief, or its soft gradients would turn into contour lines.
    `fleck` is the share of pixels that glint."""
    def kind(tile):
        art = Art(tile)
        rank, cut = art.rank(steps), depth * min(1, (art.high - art.low) / 40) ** 2

        def pixel(x, y):
            r = rank[y][x]
            shine = wet if wet and r < 0.34 else 205 if _fleck(x, y, art, fleck) else smooth + 40 * r
            return shine, 0, 0, FACE - cut * (1 - r)
        return art.paint(pixel)
    return kind


def pitted(depth, smooth, least=5, fleck=0.05, large=None):
    """Rock face in three broad levels: hollows, their deeper cores, and the worn face, which is
    smoother than the hollows. The color noise of a 16 px tile is averaged first, so a level is made
    of patches and not of single specks. A larger tile takes the kind `large`; without one it is drawn
    with clear cracks, and those sink."""
    def kind(tile):
        art = Art(tile)
        w, h = art.w, art.h
        if w > 16 or None in (v for row in art.light for v in row):
            return (large or jointed(depth * 0.6, smooth, joint=0.3, lift=16, vary=24, fleck=fleck) if w > 16 else grain(depth, smooth))(tile)
        rank = art.rank(4)
        soft = {(x, y): sum(art.light[(y + k // 3 - 1) % h][(x + k % 3 - 1) % w] for k in range(9)) for y in range(h) for x in range(w)}
        order = sorted(soft.values())

        def below(share):
            cells = [at for at, v in soft.items() if v < order[int(len(order) * share)]]
            return {at for group in patches(cells, w, h) if len(group) >= least for at in group}
        low, core = below(0.3), below(0.08)

        def pixel(x, y):
            level = 1 if (x, y) in core else 0.5 if (x, y) in low else 0
            shine = 205 if level == 0 and _fleck(x, y, art, fleck) else smooth + 40 * rank[y][x] - 24 * level
            return shine, 0, 0, FACE - depth * level
        return art.paint(pixel)
    return kind


def jointed(depth, smooth, metal=0, joint=0.16, lift=0, vary=0, groove=0, fleck=0.0):
    """Flat pieces with sunk joints: bricks, boards, cobble. A joint holds the darkest tone of the tile.
    Every piece sits up to `lift` lower than the face and is up to `vary` smoother than `smooth`;
    `groove` sinks the darker strokes inside a piece, as in wood."""
    def kind(tile):
        art = Art(tile)
        rank, edge = art.rank(3), art.sorted[0] + (art.sorted[-1] - art.sorted[0]) * joint
        cells = [(x, y) for y in range(art.h) for x in range(art.w) if art.light[y][x] is not None and art.light[y][x] > edge]
        own = {at: hash01(i, 5, 911) for i, group in enumerate(patches(cells, art.w, art.h)) for at in group}

        def pixel(x, y):
            if (x, y) not in own:
                return smooth * 0.45, 0, 0, FACE - depth
            k, r = own[x, y], rank[y][x]
            shine = 205 if _fleck(x, y, art, fleck) else smooth + vary * k + 28 * r
            return shine, metal, 0, FACE - round(k * 3) / 3 * lift - groove * (r == 0)
        return art.paint(pixel)
    return kind


def brushed(depth, smooth, streak=56, joint=0.16):
    """Bare metal: joints sink as in `jointed`, and fine horizontal strokes of unlike polish break up the
    reflection, which would otherwise fill the whole face with one color. Darker marks are dull dents."""
    def kind(tile):
        art = Art(tile)
        rank, edge = art.rank(3), art.sorted[0] + (art.sorted[-1] - art.sorted[0]) * joint
        k = max(1, art.w // 16)

        def pixel(x, y):
            if art.light[y][x] <= edge:
                return smooth * 0.5, 0, 0, FACE - depth
            stroke = hash01((x // k + int(hash01(y // k, 3, 919) * 8)) // 5, y // k, 921)
            dent = rank[y][x] == 0
            return smooth + streak * (stroke - 0.5) - 30 * dent, 255, 0, FACE - 14 * dent
        return art.paint(pixel)
    return kind


def glowing(smooth, floor=0.0):
    """Light all over, fully at the brightest pixels: flames, lava, tube cores."""
    def kind(tile):
        art = Art(tile)
        top = max(art.sorted[-1], 1)
        return art.paint(lambda x, y: (smooth, 0, 255 * max(floor, (art.light[y][x] / top) ** 1.5), FACE))
    return kind


def lamp(smooth, share=0.5):
    """A light field in a frame. The frame is dim, or gray and outside the middle of the tile."""
    def kind(tile):
        art = Art(tile)
        top = max(art.sorted[-1], 1)

        def pixel(x, y):
            v, p, middle = art.light[y][x] / top, art.px[x, y], all(abs(2 * a + 1 - n) < n / 2 for a, n in ((x, art.w), (y, art.h)))
            field = v > share and (middle or max(p[:3]) - min(p[:3]) > 0.42 * max(p[:3]))
            return (smooth, 0, 255 * v * v, FACE - 16) if field else (120, 0, 0, FACE)
        return art.paint(pixel)
    return kind


def hearth(smooth):
    """Masonry or metal around an open fire; only the flames glow."""
    def kind(tile):
        art = Art(tile)

        def pixel(x, y):
            r, g, b, _ = art.px[x, y]
            return (60, 0, r, FACE - 48) if r - b > 90 and r > 130 else (smooth, 0, 0, FACE)
        return art.paint(pixel)
    return kind


def shell(smooth, metal=255, lit=True):
    """Machine face drawn in the shared ramps at 16 px: plates, dark recesses, and signs behind
    glass. Only a sign with dark glass on two opposite sides of it glows, so painted trim, tier
    corners and rivets stay plain."""
    def kind(tile):
        art = Art(tile)

        def dark(x, y, tones=SHELL_DARK):
            return 2 <= x < 14 and 2 <= y < 14 and (art.px[x, y][:3] in tones or art.light[y][x] is not None and art.light[y][x] < 22)

        def sign(p):
            return p[:3] in SIGNS or max(p[:3]) > 130 and max(p[:3]) - min(p[:3]) > 0.45 * max(p[:3])

        def pixel(x, y):
            row, col = [dark(i, y, GLASS_EDGE) for i in range(16)], [dark(x, i, GLASS_EDGE) for i in range(16)]
            glass = 2 <= x < 14 and 2 <= y < 14 and (any(row[:x]) and any(row[x + 1:]) or any(col[:y]) and any(col[y + 1:]))
            if dark(x, y):
                return 220 if glass else 90, 0, 0, FACE - 32
            if glass and sign(art.px[x, y]):
                return 220, 0, 255 if lit else 0, FACE - 32
            shiny = metal and art.light[y][x] > 85  # darker metal would render black
            return smooth, 255 if shiny else 0, 0, FACE
        return art.paint(pixel)
    return kind


def ore(shine, metal, rock):
    """Rock of the host tile; the mineral pixels, given by `mineral(x, y)`, shine at face height."""
    def kind(tile, mineral):
        base, art = rock(tile), Art(tile)
        host = base.load()
        return art.paint(lambda x, y: (shine, metal, 0, FACE) if mineral(x, y) else host[x, y])
    return kind
