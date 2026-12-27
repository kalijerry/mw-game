"""The textile mill, one block to the metre: carding engine, spinning frame, doubler, two power looms and the
bleaching vat. The five dry machines carry a length of line shaft across the top, so a row of them reads as one."""
from pack_rig_kit import box, drum, group, curve, lamp, puffs, rig, slide, spin

RUN = ["run"]
REST = ["idle", "fault"]


def shaft(w, h, z):
    """Line shaft along x at the top, with a pulley and the flat belt that drops to the machine."""
    hangers = [box(x, h - 8, z - 2, x + 3, h, z + 2, "graphite") for x in (2, w - 5)]
    rod = [drum("x", (0, h - 6, z), 1.6, (0, w), "steel", sides=8), drum("x", (0, h - 6, z), 5, (8, 12), "brass", "steel", sides=12)]
    belt = [box(9, 18, z - 5, 11, h - 6, z - 4, "graphite"), box(9, 18, z + 4, 11, h - 6, z + 5, "graphite")]
    turning = group(rod, spin("x", (0, h - 6, z), 2), when=RUN)
    return group(hangers + belt), turning, group(rod, when=REST)


def rollers(y, z, x0, x1, radius, tex):
    part = [drum("x", (0, y, z), radius, (x0, x1), tex, "steel", sides=16)]
    return group(part, spin("x", (0, y, z), 1.5), when=RUN), group(part, when=REST)


def frame_of(w, d, top):
    """Plinth and two end stands."""
    ends = [box(x, 3, 4, x + 4, top, d - 4, "green_rivet") for x in (3, w - 7)]
    return [box(0, 0, 0, w, 3, d, "graphite")] + ends


def card():
    """A big toothed cylinder between a lap roller and the sliver can. 3 x 3 x 3."""
    solids = frame_of(48, 48, 22) + [drum("y", (40, 0, 8), 6, (3, 20), "brass", sides=12)]
    big = rollers(24, 26, 7, 41, 12, "cast_rivet")
    lap = rollers(14, 10, 7, 41, 5, "white")
    lint = puffs((24, 40, 26), 6, 2, 2, 2, "puff", (0, 2))
    return rig((3, 3, 3), group(solids), *big, *lap, *shaft(48, 48, 36), lint, lamp(43, 18, 2))


def spinning():
    """A long rail of spindles under the drafting rollers. 5 x 3 x 2."""
    spindles = [box(x, 12, 6, x + 2, 24, 8, "white") for x in range(10, 72, 6)]
    solids = frame_of(80, 32, 30) + spindles + [box(6, 9, 4, 74, 12, 12, "steel"), box(6, 30, 12, 74, 33, 22, "steel")]
    top = rollers(28, 14, 7, 73, 2.5, "brass")
    return rig((5, 3, 2), group(solids), *top, *shaft(80, 48, 24), lamp(75, 24, 2))


def doubler():
    """Two feed bobbins twisted onto one take-up drum. 3 x 3 x 2."""
    bobbins = [drum("y", (x, 0, 8), 4, (12, 24), "white", "brass", sides=10) for x in (16, 32)]
    solids = frame_of(48, 32, 24) + bobbins + [box(8, 9, 3, 40, 12, 13, "steel")]
    take = rollers(28, 18, 8, 40, 5, "white")
    return rig((3, 3, 2), group(solids), *take, *shaft(48, 48, 26), lamp(43, 18, 2))


def loom(w, cells):
    """Warp beam at the back, cloth beam in front, the batten swinging between them."""
    posts = [box(x, 22, 22, x + 3, 36, 25, "steel") for x in (8, w - 11)]
    solids = frame_of(w, 48, 22) + posts + [box(7, 36, 21, w - 7, 39, 26, "green_rivet"), box(8, 20, 10, w - 8, 21, 38, "white")]
    warp = rollers(18, 38, 8, w - 8, 6, "white")
    cloth = rollers(16, 9, 8, w - 8, 4, "brass")
    batten = [box(9, 23, 24, w - 9, 27, 27, "cast")]
    beating = group(batten, slide((0, 0, -1), curve(0.8, [(0, 0), (0.4, 7), (0.8, 0)])), when=RUN)
    parked = group(batten, when=REST)
    return rig((cells, 3, 3), group(solids), *warp, *cloth, beating, parked, *shaft(w, 48, 34), lamp(w - 5, 18, 2))


def vat():
    """An open brick-set vat on a firebox, the cloth winched through it, with a steam hood pipe. 3 x 3 x 3."""
    walls = [box(2, 10, 6, 46, 26, 10, "steel_rivet"), box(2, 10, 38, 46, 26, 42, "steel_rivet"),
             box(2, 10, 10, 6, 26, 38, "steel_rivet"), box(42, 10, 10, 46, 26, 38, "steel_rivet")]
    solids = [box(0, 0, 0, 48, 10, 48, "cast_rivet"), *walls, box(6, 20, 10, 42, 22, 38, "white"),
              *[box(x, 26, 22, x + 3, 40, 26, "steel") for x in (3, 42)], drum("y", (42, 0, 44), 3, (10, 46), "graphite", sides=8)]
    winch = rollers(38, 24, 6, 42, 5, "white")
    fire = group([box(18, 2, 0, 30, 8, 1, "fire", glow=True)], when=RUN)
    steam = puffs((24, 30, 24), 8, 3, 3.5, 3, "puff", (2, 2))
    return rig((3, 3, 3), group(solids), *winch, fire, steam, lamp(43, 4, 1))


RIGS = {"textile_card": card, "textile_frame": spinning, "textile_doubler": doubler,
        "textile_loom": lambda: loom(48, 3), "textile_wide_loom": lambda: loom(80, 5), "textile_bleach_vat": vat}
BLOCKS = {f"{name}_t3": name for name in RIGS}
CELLS = "spun"
