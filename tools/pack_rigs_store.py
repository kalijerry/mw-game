"""Energy storage, small generators, waste handling and research benches that still wore the shared shell.

One block each, standing on the ground with their fronts to the north."""
from pack_rig_kit import box, curve, drum, gear, group, puffs, rig, slide, spin, wheel
from pack_rigs_ancient import legs, moving, trough


def flywheel_t2():
    """A heavy rim turning inside an open cage, with its bearing posts and a meter box."""
    at = (8, 9, 8)
    still = [box(1, 0, 1, 15, 2, 15, "cast_rivet"), box(1, 2, 6, 3, 11, 10, "steel"), box(13, 2, 6, 15, 11, 10, "steel"),
             box(1, 2, 1, 2.5, 16, 2.5, "steel_rivet"), box(13.5, 2, 1, 15, 16, 2.5, "steel_rivet"), box(1, 2, 13.5, 2.5, 16, 15, "steel_rivet"),
             box(13.5, 2, 13.5, 15, 16, 15, "steel_rivet"), box(1, 15, 1, 15, 16, 2.5, "steel"), box(1, 15, 13.5, 15, 16, 15, "steel"),
             box(5, 2, 1, 11, 4.5, 3, "green_rivet"), box(6, 3, .8, 10, 4, 1, "lamp_amber", glow=True)]
    rotor = [*wheel("x", at, 6.2, (5.5, 10.5), "cast_rivet", "bright", spokes=6, hub=1.8), drum("x", at, 1, (2, 14), "bright", sides=8)]
    return rig((1, 1, 1), group(still), moving(rotor, spin("x", at, 600)))


def salt_heat_store_t3():
    """A fat lagged tank of molten salt with a glowing gauge and two pipes over the top."""
    at = (8, 0, 9)
    still = [box(1, 0, 2, 15, 1.5, 16, "brick"), drum("y", at, 6.6, (1.5, 13), "ceramic", sides=16), drum("y", at, 6.9, (3, 4), "steel", hollow=6, sides=16),
             drum("y", at, 6.9, (10, 11), "steel", hollow=6, sides=16), drum("y", at, 4, (13, 14.5), "ceramic", sides=12),
             drum("y", (4.5, 0, 9), 1, (13, 16), "bronze", sides=8), drum("y", (11.5, 0, 9), 1, (13, 16), "bronze", sides=8),
             box(6.5, 4, 1.6, 9.5, 10, 2.8, "graphite"), box(7.2, 5, 1.3, 8.8, 8.5, 1.6, "hot", glow=True)]
    return rig((1, 1, 1), group(still), *puffs((8, 16, 9), 5, 2, 3, 1.6, tex="puff"))


def waste_disposer_t3():
    """A hopper feeding two toothed rollers above a sealed bin."""
    still = [box(1, 0, 2, 15, 6, 14, "cast_rivet"), box(4, 1, 1.6, 12, 5, 2, "graphite"), *trough(1, 6, 2, 15, 11, 14, "steel_rivet"),
             box(1, 11, 2, 3, 15, 14, "green_rivet"), box(13, 11, 2, 15, 15, 14, "green_rivet"), box(3, 11, 12, 13, 16, 14, "green_rivet"),
             box(5, 3, 1.4, 11, 3.8, 1.6, "lamp_amber", glow=True)]
    rollers = []
    for z, period in ((5.6, 900), (10.4, -900)):
        rollers += moving([drum("x", (0, 9, z), 2, (3, 13), "cast", sides=10), *gear("x", (0, 9, z), 2, (6, 10), "bright", teeth=8, tooth=.8)],
                          spin("x", (0, 9, z), period))
    return rig((1, 1, 1), group(still), *rollers)


def flare_t3():
    """A guyed burner stack with a pilot ring; it flames while burning off."""
    at = (8, 0, 8)
    still = [box(2, 0, 2, 14, 1.5, 14, "graphite"), drum("y", at, 3, (1.5, 4), "cast_rivet", sides=10), drum("y", at, 1.6, (4, 13), "steel", sides=10),
             drum("y", at, 2.6, (13, 15), "cast_rivet", "soot", hollow=1.6, sides=10), box(2.5, 1.5, 2.5, 3.5, 8, 3.5, "steel"), box(12.5, 1.5, 12.5, 13.5, 8, 13.5, "steel"),
             box(3.5, 7, 3.5, 7, 7.6, 4.2, "bright"), box(9, 7, 11.8, 12.5, 7.6, 12.5, "bright"), box(12, 1.5, 6, 15, 5, 10, "green_rivet")]
    flame = [drum("y", at, 2, (15, 18), "fire", glow=True, sides=8), drum("y", at, 1.1, (18, 21), "hot", glow=True, sides=8)]
    flicker = slide((0, 1, 0), curve(360, [(0, 0), (120, 1), (240, -.4), (360, 0)]))
    return rig((1, 1, 1), group(still), group(flame, flicker, when=("run",)), *puffs((8, 21, 8), 6, 3, 2, 2, tex="smoke"))


def generator_rare_earth_t3():
    """A finned stator drum ringed with magnet blocks around a spinning shaft."""
    at = (8, 8, 8)
    still = [box(1, 0, 3, 15, 2, 13, "cast_rivet"), box(3, 2, 4, 13, 4, 12, "steel_rivet"),
             *[drum("z", at, 6, (z, z + 1.2), "steel", hollow=3.4, sides=16) for z in (4, 6.4, 8.8, 11.2)],
             drum("z", at, 5, (5, 11), "graphite", hollow=3.4, sides=16), box(6.5, 13, 5, 9.5, 15, 11, "green_rivet"),
             box(7, 14, 4.8, 9, 14.8, 5, "lamp_amber", glow=True), box(1.5, 2, 6, 3, 9, 10, "bronze")]
    rotor = [drum("z", at, 1.2, (2, 14), "bright", sides=8), box(5.2, 7.2, 2.4, 10.8, 8.8, 3.8, "cast"), box(7.2, 5.2, 2.4, 8.8, 10.8, 3.8, "cast")]
    return rig((1, 1, 1), group(still), moving(rotor, spin("z", at, 500)))


def bench(panel, extra):
    """The common desk of a research bench: steel legs, a top, a lit screen at the back."""
    return [*legs(1, 15, 2, 14, 8, "steel_rivet"), box(0, 8, 1, 16, 9.5, 15, "ceramic"), box(2, 2, 3, 14, 3, 13, "graphite"),
            box(3, 9.5, 12, 13, 16, 13.5, "graphite"), box(3.8, 10.3, 11.7, 12.2, 15.2, 12, panel, glow=True), *extra]


def research_bench_t5():
    """A desk with a screen, a sample rack and a stirrer."""
    still = bench("lamp_amber", [box(2, 9.5, 4, 6, 10.5, 8, "bronze"), box(2.6, 10.5, 4.6, 3.8, 13, 5.8, "water"), box(4.4, 10.5, 6.2, 5.6, 12.5, 7.4, "froth"),
                                 drum("y", (11.5, 0, 6), 2.2, (9.5, 11), "cast", sides=10)])
    stirrer = [box(9.8, 11, 5.6, 13.2, 11.6, 6.4, "bright")]
    return rig((1, 1, 1), group(still), moving(stirrer, spin("y", (11.5, 0, 6), 700)))


def research_bench_t6():
    """The same desk with a scanning arm sweeping over a specimen plate."""
    still = bench("water", [box(4, 9.5, 3, 12, 10.2, 9, "steel"), box(6.5, 10.2, 4.5, 9.5, 11, 7.5, "ore"),
                            box(1.5, 9.5, 5, 2.5, 14, 7, "steel"), box(13.5, 9.5, 5, 14.5, 14, 7, "steel")])
    arm = [box(1.5, 13, 5.5, 14.5, 14, 6.5, "bright")]
    head = [box(4.5, 11.5, 5, 6, 13, 7, "green_rivet"), box(4.9, 11.2, 5.6, 5.6, 11.5, 6.4, "hot", glow=True)]
    sweep = slide((1, 0, 0), curve(2400, [(0, 0), (1200, 5.5), (2400, 0)], ease=True))
    return rig((1, 1, 1), group(still + arm), moving(head, sweep))


def research_bench_t7():
    """The desk again with a ring of field coils holding a glowing sample."""
    at = (8, 0, 6)
    still = bench("froth", [drum("y", at, 3.6, (9.5, 10.5), "cast_rivet", sides=14), drum("y", at, 3.4, (14, 15), "cast_rivet", hollow=2.4, sides=14),
                            box(4.6, 10.5, 5.5, 5.4, 14, 6.5, "steel"), box(10.6, 10.5, 5.5, 11.4, 14, 6.5, "steel")])
    core = [box(7, 11.5, 5, 9, 13.5, 7, "lamp_amber", glow=True)]
    return rig((1, 1, 1), group(still), moving(core, spin("y", at, 1600)))


def water_mill():
    """A small side wheel dipping into a race and turning a millstone."""
    at = (8, 0, 9)
    still = [box(5, 0, 4, 16, 6, 14, "stone"), box(0, 0, 0, 5, 1, 16, "water"), drum("y", (10.5, 0, 9), 4.6, (6, 8), "stone", sides=14),
             box(14, 6, 3, 15.5, 15, 4.5, "timber"), box(14, 6, 13.5, 15.5, 15, 15, "timber"), box(14, 14, 3, 15.5, 15.5, 15, "timber")]
    stone = [drum("y", (10.5, 0, 9), 4.2, (8.2, 10.5), "stone", "graphite", sides=14), box(9.8, 10.5, 6, 11.2, 11.3, 12, "darkwood")]
    paddle = wheel("x", (0, 7, at[2]), 6, (1.5, 3.8), "darkwood", "timber", spokes=8)
    return rig((1, 1, 1), group(still), group(paddle, spin("x", (2, 7, at[2]), 3000), always=True),
               moving(stone, spin("y", (10.5, 0, 9), 2000)))


def tidal_turbine_t2():
    """A ducted rotor on a ballast base, facing the current."""
    at = (8, 9, 8)
    still = [box(1, 0, 3, 15, 2, 13, "stone"), box(6.5, 2, 7, 9.5, 4, 11, "steel_rivet"), drum("z", at, 7, (6, 10), "green_rivet", hollow=5.6, sides=16),
             drum("z", at, 1.8, (8, 13), "cast_rivet", sides=10), box(2.4, 8.5, 10, 13.6, 9.5, 11, "steel"), box(7.5, 3.5, 10, 8.5, 14.5, 11, "steel")]
    rotor = [drum("z", at, 1.4, (5.4, 7.6), "bright", sides=8), box(2.8, 8.2, 6, 13.2, 9.8, 7, "bronze"), box(7.2, 3.8, 6, 8.8, 14.2, 7, "bronze")]
    return rig((1, 1, 1), group(still), moving(rotor, spin("z", at, 1100)))


def heat_recovery_t2():
    """A bank of finned exchanger tubes with a fan drawing the hot gas through."""
    at = (8, 14, 8)
    still = [box(1, 0, 2, 15, 2, 14, "cast_rivet"), box(1, 2, 2, 3, 12, 14, "brick"), box(13, 2, 2, 15, 12, 14, "brick"),
             *[drum("x", (0, y, z), 1.1, (3, 13), "bronze", sides=8) for y in (4, 7.5, 11) for z in (5, 11)],
             *[box(x, 3, 3.5, x + .6, 11.5, 12.5, "steel") for x in (5, 7.7, 10.4)],
             box(1, 12, 2, 15, 13, 14, "steel_rivet", up="vent"), drum("y", at, 5.4, (13, 15.4), "steel", hollow=4.4, sides=16)]
    fan = [drum("y", at, 1.2, (13, 15), "cast", sides=8), box(3.8, 13.8, 7.3, 12.2, 14.4, 8.7, "bright"), box(7.3, 13.8, 3.8, 8.7, 14.4, 12.2, "bright")]
    return rig((1, 1, 1), group(still), moving(fan, spin("y", at, 450)))


ICONS = True  # items show the rig itself rather than the shared shell and emblem
RIGS = {make.__name__: make for make in (flywheel_t2, salt_heat_store_t3, waste_disposer_t3, flare_t3, generator_rare_earth_t3,
                                          research_bench_t5, research_bench_t6, research_bench_t7, water_mill, tidal_turbine_t2, heat_recovery_t2)}
BLOCKS = {name: name for name in RIGS}
