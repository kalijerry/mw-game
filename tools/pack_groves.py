"""Trees, soils, ores and dyed blocks of the wider content shards.

Trees reuse the bark, sawn end and leaf patterns of `pack_terrain` with their own
colors. Fruit trees carry their fruit in the foliage. Tiles are 16-native."""
import pack_masonry as m
import pack_ore_clumps
from pack_fine_terrain import set_nuggets
from pack_nature import olive, quiet
from pack_palette import RAMPS, TILE, centered, h, mixed, pick, ramp, vnoise
from pack_patterns import pattern_kit

# name: (leaf ramp, fruit colors, bark ramp)
TREES = {
    "citrus": (ramp("#1f4a22", "#2d6a2a", "#3f8834", "#5ba844", "#84c860"), ("#b9793a", "#d09a54"),
               ramp("#3a3026", "#54463a", "#6e5e4c", "#8a7860", "#a8967a")),
    "fruit": (ramp("#24441e", "#346228", "#488034", "#649e44", "#8cbe5e"), ("#8a3a30", "#a8503e"),
              ramp("#33241c", "#4c362a", "#664b3a", "#82634c", "#a07e62")),
    "nut": (ramp("#3a4a1c", "#526624", "#6c822e", "#8a9e3e", "#aebc5a"), ("#7a4a26", "#a06a3a"),
            ramp("#2c2824", "#443e38", "#5c544c", "#766c62", "#928678")),
    "maple": (ramp("#6a1a16", "#96281c", "#c03e22", "#e0602e", "#f68e4a"), (),
              ramp("#38302e", "#524844", "#6c605a", "#887a72", "#a6968c")),
    "palm": (ramp("#1c5236", "#287246", "#389256", "#56b06a", "#86cc88"), ("#6a4426", "#8c6038"),
             ramp("#5a4630", "#7a6242", "#9a7e56", "#b89a6c", "#d4b888")),
    "frost": (ramp("#5a86a8", "#7ca6c4", "#a0c4dc", "#c4dff0", "#ebf8ff"), (),
              ramp("#4a5464", "#64707f", "#808d9b", "#9eaab6", "#c0cad2")),
    "resin": (ramp("#223c2a", "#305434", "#426e40", "#5c8a50", "#80a868"), ("#b0783c", "#c89a58"),
              ramp("#3c2016", "#58301e", "#764228", "#945836", "#b4724a")),
    "giant": (ramp("#123a26", "#1a5232", "#266c3e", "#38884e", "#58a868"), (),
              ramp("#2a1c18", "#3e2a22", "#543a2e", "#6e4e3c", "#8a6650")),
}
# Trees stay behind what players build: greens lose most, the colored crowns keep their hue.
TREES = {name: (olive(quiet(leaf, 0.8 if name in ("maple", "frost") else 0.6, 0.75)), fruit, quiet(rind, 0.75, 0.9)) for name, (leaf, fruit, rind) in TREES.items()}
DYES = {
    "red": "#b8302e", "orange": "#dd7324", "yellow": "#e8c034", "lime": "#8cc43a", "green": "#3f8a3c", "teal": "#2a8f80",
    "cyan": "#38b0c4", "azure": "#4a8fe0", "blue": "#3a52b8", "violet": "#7046c0", "magenta": "#b844b4", "rose": "#e0708e",
}
PEAT = ramp("#17120f", "#241b16", "#33271e", "#443428", "#5a4636")
HUMUS = ramp("#1f1712", "#30231a", "#443222", "#5a442e", "#765c40")
STRAW = ramp("#8a6a24", "#b08c32", "#d0ae48", "#e6ca66", "#f6e494")
TWINE = ramp("#6e1a1a", "#9c2824", "#c83c30", "#e65e48")
# name: (vein ramp, seed)
ORES = {
    "apatite": (ramp("#1e4a44", "#2c6e64", "#46988a", "#76c2b2", "#b8ece0"), 743),
    "bauxite": (RAMPS["copper"], 721),
    "chromium": (RAMPS["zinc"], 723),
    "fluorite": (ramp("#3a2460", "#553888", "#7a58b4", "#a488d8", "#d4c0f8"), 741),
    "clay": (ramp("#6a5a64", "#8a7884", "#a896a2", "#c4b4be", "#ded2d8"), 725),
    "tungsten": (RAMPS["lead"], 729),
    "uranium": (ramp("#2a5a1c", "#418a24", "#62b832", "#92e052", "#ccff94"), 727),
}
OUTCROPS = {
    "titanium": (RAMPS["tin"], 731),
    "tungsten": (RAMPS["lead"], 733),
    "iridium": (RAMPS["quartz"], 735),
    "reef_crystal": (RAMPS["frost"], 737),
    "reef_slag": (RAMPS["amber"], 739),
}
CLUSTERS = (
    ((0, 0, 4), (1, 0, 3), (-1, 1, 2), (0, 1, 2), (1, 1, 1), (0, 2, 0)),
    ((0, 0, 4), (1, 1, 3), (2, 1, 2), (0, 1, 2), (1, 2, 1)),
    ((0, 0, 4), (1, 0, 2), (0, 1, 3), (-1, 1, 1), (1, 1, 1)),
    ((0, 0, 4), (1, -1, 3), (0, 1, 2), (1, 0, 2), (2, 0, 1)),
    ((0, 0, 3), (1, 0, 4), (2, 1, 2), (0, 1, 1), (1, 1, 2)),
)


def shades(color):
    """A five step ramp around one color: shadows turn cool, highlights warm."""
    base = tuple(int(color[i:i + 2], 16) for i in (1, 3, 5))
    return [m.mix(base, m.DARK, 0.5), m.mix(base, m.DARK, 0.25), base + (255,),
            m.mix(base, m.LIGHT, 0.22), m.mix(base, m.LIGHT, 0.45)]


def _berry(img, x, y, dark, light, k):
    """A round fruit with a glint, two design pixels wide."""
    mid = mixed(dark, light, 0.4)
    for b in range(2 * k):
        for a in range(2 * k):
            dx, dy = (a + 0.5) / k - 1, (b + 0.5) / k - 1
            if dx * dx + dy * dy < 1.05:
                img.putpixel(((x * k + a) % img.width, (y * k + b) % img.height),
                             light if dx + dy < -0.4 else mid if dx + dy < 0.4 else dark)


def _fruited(leaves, colors, seed, k=1):
    if not colors:
        return leaves
    dark, light = ramp(*colors)
    mid = mixed(dark, light, 0.4)
    for i, (bx, by) in enumerate(((3, 4), (11, 10))):  # two to a tile; more read as a pattern of dots
        x, y = bx + int(h(i, 0, seed) * 3) - 1, by + int(h(i, 1, seed) * 3) - 1
        if k > 1:
            _berry(leaves, x, y, dark, light, k)
            continue
        if leaves.getpixel((x, y))[3] == 0 and leaves.getpixel((x + 1, y + 1))[3] == 0:
            x, y = bx, by
        for dx, dy, c in ((0, 0, light), (1, 0, mid), (0, 1, mid), (1, 1, dark)):
            leaves.putpixel((x + dx, y + dy), c)
    return leaves


def _vein_spots(seed, count):
    cols = 3
    rows = 2 if count <= 6 else 3
    spots = []
    for i in range(count):
        gx, gy = i % cols, (i // cols) % rows
        sx = (gx * (TILE / cols) + 1.4 + h(i, 0, seed) * 2.6) % TILE
        sy = (gy * (TILE / rows) + 1.4 + h(i, 1, seed) * 2.8) % TILE
        spots.append((sx, sy, h(i, 2, seed)))
    return spots


def nuggets(base, colors, seed, count=6, k=1):
    """Organic mineral clusters set into `base`, lit from the top left; non-ore pixels stay identical."""
    spots = _vein_spots(seed, count)
    if k > 1:
        return set_nuggets(base, colors, spots)
    img = base.copy()
    occupied = set()
    for i, (sx, sy, _) in enumerate(spots):
        cx, cy = int(sx), int(sy)
        shape = CLUSTERS[(i + int(h(i, 3, seed) * len(CLUSTERS))) % len(CLUSTERS)]
        for dx, dy, shade in shape:
            px, py = (cx + dx) % TILE, (cy + dy) % TILE
            if (px, py) not in occupied:
                sx_sh, sy_sh = px, (py + 1) % TILE
                if (sx_sh, sy_sh) not in occupied:
                    img.putpixel((sx_sh, sy_sh), RAMPS["slate"][0])
            img.putpixel((px, py), colors[shade])
            occupied.add((px, py))
    return img


def _wool(r, seed):
    """Soft classic woven wool/cloth with subtle interlocking fiber clusters."""
    def color(x, y):
        bx, by = x % 4, y % 4
        vert = ((x // 4) + (y // 4)) % 2 == 0
        if vert:
            tone = 0.62 if bx == 1 else 0.54 if bx == 2 else 0.42 if bx == 3 else 0.48
            if by == 3:
                tone -= 0.08
        else:
            tone = 0.62 if by == 1 else 0.54 if by == 2 else 0.42 if by == 3 else 0.48
            if bx == 3:
                tone -= 0.08
        return pick(r, tone + centered(vnoise(x, y, seed, 2), 0.16) + centered(h(x, y, seed + 1), 0.12))
    return m.tile(color)


def _farmland(r, seed):
    """Crisp ploughed furrow rows seen from above with organic clod variation."""
    row = (0.16, 0.44, 0.74, 0.52)

    def color(x, y):
        wobble = 1 if h(x // 4, y // 4, seed + 2) > 0.78 else 0
        clod = centered(vnoise(x, y, seed, 2), 0.28) + centered(h(x, y, seed + 1), 0.14)
        return pick(r, row[(y + wobble) % 4] + clod)
    return m.tile(color)


def _hay():
    """Golden bundled hay bale tied with crisp braided crimson binding twine."""
    def side(x, y):
        if y in (4, 11):
            return TWINE[3] if (x + (y // 4)) % 3 == 0 else TWINE[1] if x % 3 == 1 else TWINE[2]
        if y in (5, 12):
            return pick(STRAW, 0.20 + centered(h(x, y, 740), 0.16))
        stalk = 0.54 + (0.20 if x % 3 == 0 else -0.14 if x % 3 == 2 else 0.0)
        seg = centered(h(x, y // 4, 741), 0.36) + centered(h(x, y, 742), 0.14)
        return pick(STRAW, stalk + seg)

    def top(x, y):
        dx, dy = abs(x - 7.5), abs(y - 7.5)
        d = int(max(dx, dy))
        if d <= 1:
            return pick(STRAW, 0.20 + centered(h(x, y, 743), 0.14))
        ring = 0.74 if d % 2 == 0 else 0.44
        swirl = 0.12 if (x + y) % 3 == 0 else -0.08 if (x - y) % 4 == 0 else 0.0
        return pick(STRAW, ring + swirl + centered(h(x, y, 744), 0.14))
    return m.tile(side), m.tile(top)


def _soil_clod(colors, seed, bias=0.46):
    def color(x, y):
        clod = vnoise(x, y, seed, 4) * 0.5 + vnoise(x, y, seed + 1, 2) * 0.5
        v = bias + centered(clod, 0.48) + centered(h(x, y, seed + 2), 0.16)
        return pick(colors, v)
    return m.tile(color)


def _stripes():
    return m.tile(lambda x, y: m.rim(pick(RAMPS["gold"] if (x + y) % 8 < 4 else RAMPS["coal"],
                                           0.58 + centered(h(x, y, 745), 0.16)), x, y, 0, 0, 16, 16))


def grove_tiles(size=TILE):
    """Above 16 px only the tiles that `kit` draws finer; the soils, hay and stripes are 16-native."""
    t, kit, k = {}, pattern_kit(size), size // TILE
    for i, (name, (leaf, fruit, rind)) in enumerate(TREES.items()):
        t["leaves_" + name] = _fruited(kit.leaf_tile(leaf, 701 + i * 11), fruit, 705 + i * 11, k)
        t[f"log_{name}_side"] = kit.bark(rind, 801 + i * 11)
        t[f"log_{name}_top"] = kit.cut_end(rind, RAMPS["wood"], 805 + i * 11)
    for i, (name, color) in enumerate(DYES.items()):
        t["dye_" + name] = _wool(shades(color), 901 + i * 3)
    for prefix, table in (("ore_", ORES), ("outcrop_", OUTCROPS)):
        for name, (colors, seed) in table.items():
            if prefix == "ore_":
                t[prefix + name] = pack_ore_clumps.ore(kit.stone(), name)
            else:
                t[prefix + name] = nuggets(kit.stone(), colors, seed, 9, k)
    t["soil_bog"] = _soil_clod(PEAT, 751, 0.44)
    t["soil_humus"] = _soil_clod(HUMUS, 753, 0.48)
    t["farmland_top"], t["farmland_rich_top"] = _farmland(RAMPS["soil"], 755), _farmland(HUMUS, 757)
    t["hay_bale_side"], t["hay_bale_top"] = _hay()
    t["stripe_floor"] = _stripes()
    return t


def grove_blocks():
    b = {}
    for name in TREES:
        b["leaves_" + name] = {"model": "faces", "render": "cutout", "faces": {"all": "leaves_" + name}}
        end = f"log_{name}_top"
        b["log_" + name] = {"model": "faces", "faces": {"side": f"log_{name}_side", "up": end, "down": end}}
    plain = ["dye_" + n for n in DYES] + ["ore_" + n for n in ORES] + ["outcrop_" + n for n in OUTCROPS]
    for name in [*plain, "soil_bog", "soil_humus", "stripe_floor"]:
        b[name] = {"model": "faces", "faces": {"all": name}}
    for name, side in (("farmland", "dirt"), ("farmland_rich", "soil_humus")):
        b[name] = {"model": "faces", "faces": {"up": name + "_top", "side": side, "down": side}}
    b["hay_bale"] = {"model": "faces", "faces": {"side": "hay_bale_side", "up": "hay_bale_top", "down": "hay_bale_top"}}
    return b
