"""Stations of the data centre, one block to the metre: the server bench, the liquid-cooled rack, the cooling tower
and the aggregation switch cabinet. Coolant pumps and switchgear are the shared cabinets."""

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin

RUN = ["run"]


def bench():
    """A build table with a tool rail; an arm slides along it setting boards into an open chassis. 3 x 2 x 2."""
    legs = [box(x, 0, z, x + 3, 13, z + 3, "steel") for x in (1, 44) for z in (1, 28)]
    top = [box(0, 13, 0, 48, 15, 32, "white"), box(4, 15, 6, 28, 19, 26, "graphite"), box(6, 19, 8, 26, 19.6, 24, "steel_rivet"),
           box(33, 15, 8, 45, 17, 22, "gray"), box(0, 2, 29, 48, 4, 31, "steel")]
    rail = [box(1, 15, 28, 3, 32, 31, "steel"), box(45, 15, 28, 47, 32, 31, "steel"), box(1, 29, 28, 47, 31, 31, "graphite"),
            box(30, 20, 30, 44, 28, 31, "screen", glow=True)]
    arm = [box(12, 23, 20, 16, 29, 29, "lamp_amber"), box(13, 20, 20, 15, 23, 22, "bright")]
    run = slide((1, 0, 0), curve(8, [(0, -6), (3, 8), (5, 8), (8, -6)], ease=True))
    return rig((3, 2, 2), group(legs + top + rail), group(arm, run, when=RUN), group(arm, when=["idle", "fault"]))


def rack(front=()):
    """A closed cabinet of blade trays with a coolant riser on each side; `front` adds panels that tell variants apart. 1 x 3 x 2."""
    body = [box(1, 0, 1, 15, 48, 31, "graphite"), box(0, 0, 0, 16, 2, 32, "steel"), box(0, 46, 0, 16, 48, 32, "steel")]
    trays = [box(2, y, 0.4, 14, y + 2.6, 1, "vent_white") for y in range(4, 44, 4)]
    pipes = [drum("y", (x, 0, 30), 1, (2, 46), tex, sides=8) for x, tex in ((0.9, "cyan"), (15.1, "copper"))]
    on = group([box(12, y + 0.8, 0, 13.4, y + 1.8, 0.4, "cyan", glow=True) for y in range(4, 44, 4)], when=RUN)
    return rig((1, 3, 2), group(body + trays + pipes + list(front)), on, lamp(8, 44, 3))


def neural_rack():
    """The same cabinet with a lit culture window over the middle trays."""
    return rack([box(3, 15, 0, 13, 33, 0.4, "cyan", glow=True), box(3, 23.4, -0.0, 13, 24.6, 0.2, "steel")])


def predictive_rack():
    """The same cabinet with an amber forecast panel near the top."""
    return rack([box(3, 34, 0, 13, 43, 0.4, "lamp_amber", glow=True)])


def tower():
    """A slatted basin, four posts and the shroud with its fan; warm water falls through the fill. 3 x 4 x 3."""
    basin = [box(0, 0, 0, 48, 8, 48, "gray"), box(2, 8, 2, 46, 8.6, 46, "cyan")]
    posts = [box(x, 8, z, x + 4, 46, z + 4, "steel") for x in (1, 43) for z in (1, 43)]
    slats = [box(3, y, z, 45, y + 2, z + 1.4, "white") for y in range(14, 40, 6) for z in (1.4, 45.2)]
    fill = [box(8, 16, 8, 40, 36, 40, "steel_rivet")]
    shroud = [drum("y", (24, 0, 24), 23, (46, 64), "white", "graphite", hollow=20, sides=16), box(2, 44, 2, 46, 46, 46, "steel")]
    blades = [box(8, 54, 22, 40, 55, 26, "graphite"), box(22, 54, 8, 26, 55, 40, "graphite"), drum("y", (24, 0, 24), 4, (52, 58), "steel", sides=10)]
    return rig((3, 4, 3), group(basin + posts + slats + fill + shroud), group(blades, spin("y", (24, 55, 24), 1.2), when=RUN),
               group(blades, when=["idle", "fault"]), puffs((24, 58, 24), 6, 4, 3, 4, "puff", (1, 1)))


def switch():
    """A narrow cabinet of ports with fibre trays on top. 1 x 2 x 1."""
    body = [box(1, 0, 2, 15, 30, 15, "white"), box(0, 0, 0, 16, 2, 16, "graphite"), box(0, 30, 1, 16, 32, 16, "lamp_amber")]
    ports = [box(2, y, 1.2, 14, y + 3, 2, "graphite") for y in range(5, 27, 6)]
    links = group([box(x, y + 1, 0.8, x + 1.2, y + 2, 1.2, "cyan", glow=True) for y in range(5, 27, 6) for x in (3.5, 6.5, 9.5, 12)], when=RUN)
    return rig((1, 2, 1), group(body + ports), links)


def burnin():
    """An open burn-in frame: two shelves of bare servers under load with a warm exhaust hood. 2 x 2 x 2."""
    posts = [box(x, 0, z, x + 2, 30, z + 2, "steel") for x in (0, 30) for z in (1, 29)]
    shelves = [box(0, y, 1, 32, y + 1.4, 31, "steel_rivet") for y in (4, 16)]
    servers = [box(x, y, 4, x + 12, y + 6, 28, "graphite") for x in (3, 17) for y in (5.4, 17.4)]
    hood = [box(0, 30, 0, 32, 32, 32, "white", up="vent_white")]
    hot = group([box(x + 1, y, 3.4, x + 11, y + 1.2, 4, "lamp_amber", glow=True) for x in (3, 17) for y in (7, 19)], when=RUN)
    return rig((2, 2, 2), group(posts + shelves + servers + hood), hot)


RIGS = {"dc_burnin": burnin, "dc_bench": bench, "dc_rack": rack, "dc_tower": tower, "dc_switch": switch,
        "dc_neural_rack": neural_rack, "dc_predictive_rack": predictive_rack}
# 换代的装配台和机柜沿用同一副骨架。
BLOCKS = {**{f"{k}_t6": k for k in ("dc_bench", "dc_rack", "dc_tower", "dc_switch")}, "dc_burnin_t5": "dc_burnin", "dc_bench_optical": "dc_bench", "dc_bench_t5": "dc_bench", "dc_bench_sched": "dc_bench", "dc_rack_sched": "dc_rack", "dc_bench_accel": "dc_bench", "dc_rack_accel": "dc_rack", "dc_bench_air": "dc_bench", "dc_rack_air": "dc_rack", "dc_rack_optical": "dc_rack",
          "dc_rack_neural": "dc_neural_rack", "dc_rack_predictive": "dc_predictive_rack"}
CELLS = "shape"
