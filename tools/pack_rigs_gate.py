"""The warp gate building site, one block to the metre: the hoist, the coolant cart and the surge bank that stand round
the gate, and the nineteen dedicated lines. The lines share one gantry frame; what lies on the bed tells them apart."""

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin

RUN = ["run"]
REST = ["idle", "fault"]


def crane():
    """A mast with a winch head; the hook runs up and down while it hoists. 1 x 5 x 1."""
    base = [box(0, 0, 0, 16, 3, 16, "hazard"), box(2, 3, 2, 14, 5, 14, "graphite")]
    mast = [box(x, 5, z, x + 2, 68, z + 2, "lamp_amber") for x in (3, 11) for z in (3, 11)]
    rungs = [box(5, y, 3, 11, y + 1, 4, "steel") for y in range(10, 64, 8)]
    head = [box(1, 68, 1, 15, 76, 15, "graphite"), box(2, 70, 0, 14, 74, 1, "screen", glow=True),
            box(6, 76, 6, 10, 80, 10, "steel")]
    hook = [box(7.5, 40, 7.5, 8.5, 68, 8.5, "bright"), box(6, 36, 6, 10, 40, 10, "steel")]
    run = slide((0, 1, 0), curve(6, [(0, -18), (3, 6), (6, -18)], ease=True))
    return rig((1, 5, 1), group(base + mast + rungs + head), group(hook, run, when=RUN), group(hook, when=REST))


def chiller():
    """A cold source on skids: a jacketed tank with a fan on top. 1 x 2 x 1."""
    skids = [box(x, 0, 0, x + 3, 3, 16, "graphite") for x in (1, 12)]
    tank = [drum("y", (8, 0, 8), 7, (3, 24), "white", "steel", sides=12), box(0, 8, 6, 2, 20, 10, "cyan"),
            box(14, 8, 6, 16, 20, 10, "copper"), box(4, 10, 0.4, 12, 18, 1.4, "screen", glow=True)]
    cowl = [drum("y", (8, 0, 8), 6, (24, 29), "steel", hollow=5, sides=12)]
    blades = [box(3.5, 25, 7, 12.5, 26, 9, "graphite"), box(7, 25, 3.5, 9, 26, 12.5, "graphite")]
    return rig((1, 2, 1), group(skids + tank + cowl), group(blades, spin("y", (8, 25.5, 8), 0.8), when=RUN),
               group(blades, when=REST), puffs((8, 28, 8), 5, 3, 2.5, 3, "puff", (1, 1)))


def surge():
    """Four capacitor cans strapped on a plate, one bus bar across them. 1 x 2 x 1."""
    plate = [box(0, 0, 0, 16, 3, 16, "graphite")]
    cans = [drum("y", (x, 0, z), 3.4, (3, 22), "cyan", "steel", sides=8) for x in (4.5, 11.5) for z in (4.5, 11.5)]
    straps = [box(0.6, 12, 0.6, 15.4, 14, 15.4, "steel")]
    bar = [box(3, 22, 7, 13, 25, 9, "copper")]
    on = group([box(6, 25, 7, 10, 27, 9, "cyan", glow=True)], when=RUN)
    return rig((1, 2, 1), group(plate + cans + straps + bar), on, lamp(8, 25, 2))


def rail():
    """A floor slab with two bright rails; cranes and coolant carts stand on it. 1 x 1 x 1."""
    solids = [box(0, 0, 0, 16, 14, 16, "graphite")]
    solids += [box(x, 14, 0, x + 2, 16, 16, "bright") for x in (3, 11)]
    solids += [box(0, 14, z, 16, 15, z + 2, "timber") for z in (2, 8, 13)]
    return rig((1, 1, 1), group(solids))


def beam(tex):
    """A lattice girder lying along the bed."""
    chords = [box(20, y, z, 92, y + 3, z + 3, tex) for y in (14, 26) for z in (26, 40)]
    posts = [box(x, 17, z, x + 3, 26, z + 3, tex) for x in range(20, 92, 17) for z in (26, 40)]
    return chords + posts


def ring(tex):
    """A ring standing on two chocks."""
    hoop = [drum("z", (56, 34, 0), 20, (30, 38), tex, hollow=14, sides=16)]
    return hoop + [box(x, 14, 28, x + 6, 18, 40, "timber") for x in (42, 64)]


def pane(tex):
    """A framed slab held upright."""
    frame = [box(30, 14, 31, 34, 52, 37, "steel"), box(78, 14, 31, 82, 52, 37, "steel"), box(34, 48, 31, 78, 52, 37, "steel")]
    return frame + [box(34, 14, 33, 78, 48, 35, tex)]


def cylinder(tex):
    """A pressure vessel on saddles."""
    hull = [drum("x", (0, 28, 34), 13, (26, 86), tex, "steel", sides=12)]
    return hull + [box(x, 14, 24, x + 6, 20, 44, "graphite") for x in (34, 72)]


def cabinets(tex):
    """Three tall cabinets with lit fronts."""
    shells = [box(x, 14, 26, x + 18, 46, 44, tex) for x in (24, 47, 70)]
    return shells + [box(x + 3, 30, 25, x + 15, 42, 26, "screen", glow=True) for x in (24, 47, 70)]


def modules(tex):
    """Two rows of squat units, each with a brass coupling."""
    units = [box(x, 14, z, x + 14, 26, z + 12, tex) for x in (24, 42, 60, 78) for z in (20, 38)]
    return units + [box(x + 5, 26, z + 4, x + 9, 30, z + 8, "brass") for x in (24, 42, 60, 78) for z in (20, 38)]


def line(load, tex, trim_tex):
    """A dedicated line: a bed under a travelling gantry, a control desk at one end. 7 x 4 x 4."""
    bed = [box(14, 0, 16, 98, 10, 52, "graphite"), box(14, 10, 16, 98, 14, 20, trim_tex),
           box(14, 10, 48, 98, 14, 52, trim_tex)]
    rails = [box(14, 0, z, 98, 3, z + 4, "steel") for z in (4, 58)]
    desk = [box(0, 0, 20, 12, 16, 44, "gray"), box(1, 16, 22, 11, 26, 24, "screen", glow=True)]
    cabinet = [box(100, 0, 18, 112, 30, 50, "white"), box(100, 30, 18, 112, 33, 50, trim_tex)]
    bridge = [box(52, 3, z, 60, 58, z + 4, "lamp_amber") for z in (4, 58)]
    bridge += [box(52, 58, 4, 60, 63, 62, "lamp_amber"), box(54, 54, 30, 58, 58, 38, "graphite"),
               box(55, 50, 32, 57, 54, 36, "bright")]
    run = slide((1, 0, 0), curve(10, [(0, -30), (5, 30), (10, -30)], ease=True))
    return rig((7, 4, 4), group(bed + rails + desk + cabinet + load(tex)), group(bridge, run, when=RUN),
               group(bridge, when=REST), lamp(106, 33, 34))


# plant -> (what lies on the bed, its surface, the stripe along the bed)
LINES = {
    "steel": (beam, "steel", "hot"),
    "cement": (modules, "stone", "gray"),
    "alum": (ring, "bright", "white"),
    "glass": (pane, "cyan", "white"),
    "ship": (cylinder, "steel_rivet", "red"),
    "copper": (beam, "copper", "brass"),
    "battery": (cabinets, "green", "hazard"),
    "solar": (pane, "violet", "steel"),
    "refinery": (cylinder, "green_rivet", "hazard"),
    "water": (cylinder, "white", "cyan"),
    "pack": (cabinets, "graphite", "cyan"),
    "pcb": (modules, "green", "copper"),
    "display": (pane, "screen", "graphite"),
    "datacenter": (cabinets, "steel", "violet"),
    "silicon": (ring, "violet", "cyan"),
    "robot": (modules, "lamp_amber", "graphite"),
    "car": (modules, "red", "graphite"),
    "rocket": (cylinder, "white", "red"),
    "air": (beam, "white", "lamp_amber"),
}


RIGS = {"gate_crane": crane, "gate_chiller": chiller, "gate_surge_bank": surge, "gate_rail": rail}
RIGS.update({f"gate_line_{name}": (lambda spec=spec: line(*spec)) for name, spec in LINES.items()})
BLOCKS = {name: name for name in RIGS}
CELLS = "shape"
