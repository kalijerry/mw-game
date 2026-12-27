"""The cooling-water and refrigeration plant, one block each so that pipe runs laid to them keep fitting.

The pipes themselves are not rigs: they join up like other conduits (see `pack_manifest`)."""
from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin, wheel
from pack_rigs_works import RUN

ICONS = True


def moving(solids, op):
    """Parts that move while the machine runs and rest in place otherwise."""
    return [group(solids, op, when=RUN), group(solids, when=["idle", "fault"])]


def fan(x, y, z, r, speed=500):
    """A flat fan under a round guard, turning about the upright axis."""
    blades = [box(x - r + .6, y, z - .8, x + r - .6, y + .6, z + .8, "bright"), box(x - .8, y, z - r + .6, x + .8, y + .6, z + r - .6, "bright"),
              drum("y", (x, 0, z), 1.2, (y, y + 1.2), "graphite", sides=8)]
    return [group([drum("y", (x, 0, z), r + .7, (y - .5, y + 1.5), "gray", hollow=r, sides=14)]), *moving(blades, spin("y", (x, 0, z), speed))]


def flanges(y, z=0):
    """Two stub pipes on the north face."""
    return [drum("z", (x, y, 0), 2, (z, z + 2), "bright", "graphite", sides=10) for x in (4, 12)]


def air_cooler_bank_t4():
    """A finned deck on stilts with two fans on top."""
    still = [*[box(x, 0, z, x + 1.5, 9, z + 1.5, "steel") for x in (0, 14.5) for z in (0, 14.5)],
             box(0, 6, 1, 16, 9, 15, "vent"), box(0, 9, 0, 16, 10, 16, "steel_rivet"), box(1.5, 2, 6, 14.5, 4, 10, "copper")]
    return rig((1, 1, 1), group(still), *fan(4, 10.5, 8, 3.2), *fan(12, 10.5, 8, 3.2, 560), *lamp(14, 10, 2))


def cooling_tower_wet_t4():
    """A waisted tower over a water basin, breathing vapour."""
    at = (8, 0, 8)
    still = [drum("y", at, 8, (0, 3), "stone", "water", sides=16), drum("y", at, 6.8, (3, 7), "white", hollow=5.4, sides=16),
             drum("y", at, 5.6, (7, 12), "white", hollow=4.4, sides=16), drum("y", at, 6.2, (12, 16), "white", "graphite", hollow=5, sides=16),
             drum("y", at, 6.4, (15, 16), "gray", hollow=5.4, sides=16)]
    return rig((1, 1, 1), group(still), *puffs((8, 16, 8), 10, 4, 3.5, 2.6, tex="puff"))


def river_intake_t4():
    """A screened inlet and a standing pump that draws river water."""
    still = [box(0, 0, 0, 16, 2, 16, "stone"), box(1, 2, 0, 15, 5, 3, "water"), *[box(x, 2, 0, x + 1, 9, 1, "steel") for x in range(1, 16, 3)],
             box(1, 8, 0, 15, 9, 1, "steel"), drum("y", (8, 0, 10), 4.5, (2, 9), "green_rivet", sides=14), drum("z", (8, 6, 0), 2, (1, 7), "green", sides=10),
             drum("y", (8, 0, 10), 3, (9, 14), "cast", "graphite", sides=12)]
    coupling = [box(5.4, 14, 9.2, 10.6, 15.4, 10.8, "hazard"), drum("y", (8, 0, 10), 1.4, (14, 16), "bright", sides=8)]
    return rig((1, 1, 1), group(still), *moving(coupling, spin("y", (8, 0, 10), 700)), *lamp(2, 2, 13))


def chiller(body, shell, lid):
    """Two shell-and-tube barrels stacked over a compressor whose flywheel shows at the side."""
    return [box(0, 0, 1, 16, 2, 15, "graphite"), drum("x", (0, 6, 6), 4, (1, 12), body, "gray", sides=14), drum("x", (0, 12, 10), 3.4, (1, 12), shell, "gray", sides=14),
            box(2, 2, 9, 11, 8, 14, "cast"), box(12, 2, 3, 15, 10, 13, lid), drum("y", (4, 0, 6), 1, (9, 15), "copper", sides=8), box(3, 14, 5, 5, 15.4, 10, "copper")]


def chiller_water_t4():
    fly = wheel("x", (0, 6, 11), 3.6, (15, 16), "graphite", "bright", spokes=4, sides=12)
    return rig((1, 1, 1), group(chiller("green", "green", "gray")), *moving(fly, spin("x", (15, 6, 11), 900)), *lamp(13, 10, 5))


def chiller_brine_t4():
    fly = wheel("x", (0, 6, 11), 3.6, (15, 16), "graphite", "brass", spokes=6, sides=12)
    frost = [drum("x", (0, 12, 10), 3.7, (x, x + 1.2), "white", hollow=3.2, sides=14) for x in (3, 6, 9)]
    return rig((1, 1, 1), group(chiller("steel", "white", "gray") + frost), *moving(fly, spin("x", (15, 6, 11), 700)), *lamp(13, 10, 5))


def brine_freezer_t4():
    """A frosted tunnel: a belt runs blocks of food in under a cold hood."""
    still = [*[box(x, 0, z, x + 1.5, 5, z + 1.5, "steel") for x in (0, 14.5) for z in (2, 12.5)], box(0, 5, 2, 16, 6, 14, "belt"),
             box(3, 6, 2, 13, 14, 3.5, "white"), box(3, 6, 12.5, 13, 14, 14, "white"), box(3, 12.5, 3.5, 13, 14, 12.5, "white"),
             box(3.5, 11, 3.5, 4, 12.5, 12.5, "cyan", glow=True), box(12, 11, 3.5, 12.5, 12.5, 12.5, "cyan", glow=True), drum("y", (8, 0, 8), 2, (14, 16), "steel", "vent", sides=10)]
    goods = [box(.5, 6, 6, 3.5, 8, 9, "ceramic")]
    run = slide((1, 0, 0), curve(2400, [(0, 0), (2400, 12)]))
    return rig((1, 1, 1), group(still), *moving(goods, run), *lamp(14, 6, 13), *puffs((14, 7, 8), 3, 3, 2, 1, tex="puff"))


def cold_exchanger_t4():
    """A pack of plates clamped between two end frames, with a coolant stub at each corner."""
    still = [box(1, 0, 3, 3, 15, 13, "cast_rivet"), box(13, 0, 3, 15, 15, 13, "cast_rivet"), *[box(x, 1.5, 4, x + .9, 13.5, 12, "bright") for x in (3.6, 5.4, 7.2, 9, 10.8)],
             box(3, 2, 4.5, 13, 13, 11.5, "cyan"), *[drum("x", (0, y, 8), .8, (0, 16), "steel", sides=8) for y in (14.5,)],
             *[drum("z", (x, y, 0), 1.8, (0, 3), t, "graphite", sides=10) for x, y, t in ((2, 3, "copper"), (14, 11, "copper"), (2, 11, "steel"), (14, 3, "steel"))]]
    return rig((1, 1, 1), group(still), *lamp(8, 15, 8))


def jacket_reactor_t4():
    """A domed vessel inside a cooling jacket, stirred from a motor on top."""
    at = (8, 0, 8)
    still = [*[box(x, 0, z, x + 2, 4, z + 2, "steel") for x in (2, 12) for z in (2, 12)], drum("y", at, 6, (3, 10), "steel_rivet", sides=16),
             drum("y", at, 6.5, (4, 5), "copper", hollow=5.8, sides=16), drum("y", at, 6.5, (8, 9), "copper", hollow=5.8, sides=16),
             drum("y", at, 4.6, (10, 11.5), "bright", sides=14), box(6, 11.5, 6, 10, 14, 10, "green_rivet"), box(.5, 5, 7, 2, 7, 9, "bright")]
    coupling = [box(5.5, 14, 7.3, 10.5, 15, 8.7, "hazard"), drum("y", at, 1, (14, 16), "bright", sides=8)]
    return rig((1, 1, 1), group(still), *moving(coupling, spin("y", at, 1100)), *lamp(13, 4, 13))


def quench_tank_t4():
    """An open tank of cold liquid with a hoist that dips the work and lifts it out."""
    still = [box(0, 0, 0, 16, 1, 16, "graphite"), box(0, 1, 0, 16, 8, 1.5, "cast_rivet"), box(0, 1, 14.5, 16, 8, 16, "cast_rivet"),
             box(0, 1, 1.5, 1.5, 8, 14.5, "cast_rivet"), box(14.5, 1, 1.5, 16, 8, 14.5, "cast_rivet"), box(1.5, 1, 1.5, 14.5, 6, 14.5, "water"),
             box(0, 8, 7, 1.5, 16, 9, "steel"), box(14.5, 8, 7, 16, 16, 9, "steel"), box(0, 14.5, 7, 16, 16, 9, "hazard")]
    basket = [box(5, 8, 5, 11, 9, 11, "graphite"), box(6, 9, 6, 10, 11, 10, "ingot"), box(7.6, 9, 7.6, 8.4, 15, 8.4, "bright")]
    dip = slide((0, 1, 0), curve(3200, [(0, 0), (900, -4), (2200, -4), (3200, 0)], ease=True))
    return rig((1, 1, 1), group(still), *moving(basket, dip))


RIGS = {f.__name__: f for f in (air_cooler_bank_t4, cooling_tower_wet_t4, river_intake_t4, chiller_water_t4, chiller_brine_t4,
                                brine_freezer_t4, cold_exchanger_t4, jacket_reactor_t4, quench_tank_t4)}
BLOCKS = {name: name for name in RIGS}
