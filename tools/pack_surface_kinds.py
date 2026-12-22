"""Surface kinds: turn a finished color tile into its surface map.

A surface map has the size of its tile and four linear channels: R smoothness, G metal
(0 or 255), B glow mask, A height, where 255 is the block's face and the full range is a
quarter block. Heights come in flat steps on the drawn pixels, never as smooth noise, and
never reach 0, so tools that clear fully transparent pixels keep the other channels.
Natural ground is in `pack_surface_ground`. Every kind is a function `tile -> map`; `pack_surface_rules` says which tile takes which."""
from zlib import crc32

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

    def seed(self):
        """A number of the drawing itself, so two tiles never share their random marks."""
        return crc32(self.tile.tobytes()) & 0xFFFF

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


def flat(smooth, metal=0):
    return lambda tile: Art(tile).paint(lambda x, y: (smooth, metal, 0, FACE))


def grain(depth, smooth, steps=4):
    """Rough or fibrous material: lighter pixels stand higher. A tile painted in nearly one tone gets
    nearly no relief, or its soft gradients would turn into contour lines."""
    def kind(tile):
        art = Art(tile)
        rank, cut = art.rank(steps), depth * min(1, (art.high - art.low) / 40) ** 2
        return art.paint(lambda x, y: (smooth + 40 * rank[y][x], 0, 0, FACE - cut * (1 - rank[y][x])))
    return kind


def jointed(depth, smooth, joint=0.16, lift=0, vary=0, groove=0, fiber=0):
    """Flat pieces with sunk joints: bricks, boards, cobble. A joint holds the darkest tone of the tile.
    Every piece sits up to `lift` lower than the face and is up to `vary` smoother than `smooth`;
    `groove` sinks the darker strokes inside a piece. A tile finer than 16 px is drawn without any
    texture inside its pieces, so there `fiber` adds it: strokes `fiber` px long, or specks when it is 1."""
    def kind(tile):
        art = Art(tile)
        rank, edge = art.rank(3), art.sorted[0] + (art.sorted[-1] - art.sorted[0]) * joint
        cells = [(x, y) for y in range(art.h) for x in range(art.w) if art.light[y][x] is not None and art.light[y][x] > edge]
        own = {at: hash01(*group[0], 911) for group in patches(cells, art.w, art.h) for at in group}

        def pixel(x, y):
            if (x, y) not in own:
                return smooth * 0.45, 0, 0, FACE - depth
            k, r, rough = own[x, y], rank[y][x], 0
            if fiber and art.w > 16:
                rough = hash01((x + int(hash01(y, 7, 913) * 9)) // fiber, y, 915) < 0.3
            return smooth + vary * k + 28 * r - 34 * rough, 0, 0, FACE - round(k * 3) / 3 * lift - groove * (r == 0)
        return art.paint(pixel)
    return kind


def brushed(depth, smooth, streak=26):
    """Bare metal: seams sink, and fine strokes of unlike polish break up the reflection, which would
    otherwise fill the whole face with one color. Darker marks are dull dents. Seams are not metal: a dark
    metal would render black."""
    def kind(tile):
        art = Art(tile)
        rank, edge = art.rank(3), art.sorted[0] + (art.sorted[-1] - art.sorted[0]) * 0.16
        seed = art.seed()

        def pixel(x, y):
            if art.light[y][x] <= edge:
                return smooth * 0.5, 0, 0, FACE - depth
            row = hash01(3, y, seed)
            stroke = (row + hash01((x + int(row * 16)) // 7, y, seed + 1)) / 2
            dent = rank[y][x] == 0
            return smooth + 2 * streak * (stroke - 0.5) - 16 * dent, 255, 0, FACE - 8 * dent
        return art.paint(pixel)
    return kind


def paned(frame, glass=235, sunk=30):
    """A frame, drawn by another kind, around clear or watery fields: panes of a door, water in a basin."""
    def kind(tile):
        base, art = frame(tile).load(), Art(tile)

        def pixel(x, y):
            r, _, b, _ = art.px[x, y]
            return (glass, 0, 0, FACE - sunk) if b >= r + 8 else base[x, y]
        return art.paint(pixel)
    return kind


def strapped(body):
    """A wooden chest: metal straps at the columns where `pack_chests` and the modern pack draw them."""
    def kind(tile):
        base, art = body(tile).load(), Art(tile)
        columns = (2, 3, 12, 13) if art.w == 16 else (0, 1, 14, 15)

        def pixel(x, y):
            if x * 16 // art.w in columns and art.light[y][x] > 60:
                return 176, 255, 0, FACE
            r, g, b, a = base[x, y]
            return r, g, b, min(a, FACE - 14)
        return art.paint(pixel)
    return kind


def tube(smooth):
    """Rails and rings of cables and pipes: metal where the drawing is bright, sunk between."""
    def kind(tile):
        art = Art(tile)
        return art.paint(lambda x, y: (smooth, 255, 0, FACE) if art.light[y][x] > 85 else (120, 0, 0, FACE - 24 * (art.light[y][x] < 40)))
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


def hearth(smooth, metal=0):
    """Masonry or metal around an open fire; only the flames glow."""
    def kind(tile):
        art = Art(tile)

        def in_middle(x, y):  # a brass casing has the colors of fire
            return not metal or 4 <= x * 16 // art.w < 12 and 7 <= y * 16 // art.h < 14

        def pixel(x, y):
            r, g, b, _ = art.px[x, y]
            return (60, 0, r, FACE - 48) if r - b > 90 and r > 130 and in_middle(x, y) else (smooth, metal if art.light[y][x] > 85 else 0, 0, FACE)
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
