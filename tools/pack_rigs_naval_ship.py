"""The ironclad look sample put together as one model each: the whole ship (grouped by part) and the four
test walls.

A block is added under the hull's `WL` and on the north side, so that nothing lies below or before the
model's corner. Smoke is left out: it is only there for pictures. Samples only (no `BLOCKS`)."""
import math

from gen_bodies_extent import extent
from pack_naval_lean import join, trim
from pack_rig_kit import group, rig
from pack_rigs_naval import RIGS as GUNS
from pack_rigs_naval_deck import RIGS as GEAR
from pack_rigs_naval_hull import RIGS as HULLS
from pack_rigs_naval_hull import sections
from pack_rigs_naval_wall import RIGS as WALLS

DECK = 8  # the deck, in blocks over the keel
PARTS = {**GUNS, **GEAR, **HULLS, **WALLS}
SWAP = {"x": "z", "z": "x", "y": "y"}


def layout(hurt):
    """(part, west block, bottom block, north block, quarter turns), bow to the east."""
    hit = "_hit" if hurt else ""
    out = [("naval_hull" + hit, 0, 0, 0, 0), ("naval_turret" + hit, 76, DECK, 3, 3), ("naval_turret", 13, DECK, 3, 1),
           ("naval_conning", 57, DECK, 3, 3), ("naval_funnel" + hit, 39, DECK, 5, 1), ("naval_funnel", 50, DECK, 5, 1),
           ("naval_windlass", 97, DECK, 6, 3), ("naval_anchor", 99, DECK, 10, 3), ("naval_boat", 44, DECK, 13, 1), ("naval_boat", 44, DECK, 3, 1)]
    for k, x in enumerate((34, 59, 70)):
        out += [("naval_secondary" + (hit if k == 1 else ""), x, DECK, 12, 2), ("naval_secondary", x, DECK, -1, 0)]
    return out


def moved(solid, turns, size, at):
    """The solid as a rig of `size` blocks standing at block `at`, turned `turns` quarters counterclockwise."""
    w, d = size[0] * 16, size[2] * 16
    tw, td = (w, d) if turns % 2 == 0 else (d, w)

    def point(p):
        x, y, z = p[0] - w / 2, p[1], p[2] - d / 2
        for _ in range(turns % 4):
            x, z = z, -x
        return [round(x + tw / 2 + at[0] * 16, 4), round(y + at[1] * 16, 4), round(z + td / 2 + at[2] * 16, 4)]

    out = dict(solid)
    if "box" in solid:
        a, b = point(solid["box"][:3]), point(solid["box"][3:])
        out["box"] = [*map(min, a, b), *map(max, a, b)]
    else:
        drum = dict(solid["drum"])
        i = "xyz".index(drum["axis"])
        ends = []
        for s in drum["span"]:
            p = list(drum["at"])
            p[i] = s
            ends.append(point(p))
        axis = SWAP[drum["axis"]] if turns % 2 else drum["axis"]
        j = "xyz".index(axis)
        drum.update(axis=axis, at=ends[0], span=sorted(e[j] for e in ends))
        out["drum"] = drum
    if "turn" in solid:
        turn = solid["turn"]
        axis = SWAP[turn["axis"]] if turns % 2 else turn["axis"]
        back = (turn["axis"] == "x" and turns % 4 in (1, 2)) or (turn["axis"] == "z" and turns % 4 in (2, 3))
        out["turn"] = {"axis": axis, "deg": -turn["deg"] if back else turn["deg"], "pivot": point(turn["pivot"])}
    return out


def solids_of(name, x, y, z, turns, made):
    part = made.get(name) or made.setdefault(name, PARTS[name]())
    return [moved(s, turns, part["size"], (x, y, z)) for g in part["groups"] if not g.get("ops") for s in g["solids"]]


def fit(groups):
    """Still (name, solids) groups as one rig, moved by whole blocks so that nothing lies before its corner."""
    spans = [extent(s) for _, solids in groups for s in solids]
    low = [min(0, math.floor((min(lo[k] for lo, _ in spans) + 1) / 16)) for k in range(3)]
    size = [math.ceil((max(hi[k] for _, hi in spans) - 1) / 16) - low[k] for k in range(3)]
    out = []
    for name, solids in groups:
        if any(low):
            solids = [{**s, **moved(s, 0, (0, 0, 0), [-v for v in low])} for s in solids]
        out.append(group(solids) | ({"name": name} if name else {}))
    return rig(size, *out)


def together(places):
    made = {}
    return fit([(None, [s for place in places for s in solids_of(*place, made)])])


def label(name, x, z):
    """Where a placed part goes in the outliner. The bow is east, so north is the port side."""
    board = "左舷" if z < 8 else "右舷"
    if name.startswith("naval_turret"):
        return "主炮/" + ("前主炮塔" if x > 40 else "后主炮塔")
    if name.startswith("naval_secondary"):
        return f"副炮/{board}{'后中前'[(34, 59, 70).index(x)]}"
    if name.startswith("naval_funnel"):
        return "烟囱/" + ("前烟囱" if x > 45 else "后烟囱")
    fixed = {"naval_conning": "上层建筑/指挥塔舰桥和桅杆", "naval_windlass": "锚机和锚/锚机", "naval_anchor": "锚机和锚/锚"}
    return fixed.get(name) or f"舢板/{board}"


def planks(solids):
    """Long runs of deck take the planks without nails, which the editor can stretch without smearing."""
    long = lambda s: s["tex"].get("all") == "rig_nv_deck" and s["box"][3] - s["box"][0] > 16
    return [{**s, "tex": {"all": "rig_nv_deck_long"}} if "box" in s and long(s) else s for s in solids]


def ship(hurt=False):
    """The whole ship, its pieces grouped by part and thinned where nothing shows."""
    groups, made = [(name, planks(join(solids))) for name, solids in sections(hurt)], {}
    for place in layout(hurt)[1:]:
        groups.append((label(place[0], place[1], place[3]), solids_of(*place, made)))
    return fit(trim(groups))


def alone(*names):
    return together([(n, 6 * k, 0, 0, 0) for k, n in enumerate(names)])


def walls():
    """Left to right: riveted level, riveted on end, welded level, welded on end. Whole above, shot below."""
    places = []
    for k, (kind, way) in enumerate((("weld", "v"), ("weld", "h"), ("riv", "v"), ("riv", "h"))):
        places += [(f"naval_wall_{kind}_{way}", 8 * k, 5, 2, 0), (f"naval_wall_{kind}_{way}_hit", 8 * k, 0, 2, 0)]
    return together(places)


RIGS = {"naval_ship": ship, "naval_ship_hit": lambda: ship(True), "naval_plates": walls,
        "naval_gun_main": lambda: alone("naval_turret"), "naval_gun_main_hit": lambda: alone("naval_turret_hit"),
        "naval_gun_small": lambda: alone("naval_secondary"), "naval_chimney": lambda: alone("naval_funnel"),
        "naval_anchor_gear": lambda: alone("naval_windlass", "naval_anchor"), "naval_tower": lambda: alone("naval_conning")}
