"""Desks, controllers and endgame devices that still wore the shared shell.

One block each, standing on the ground with their fronts to the north."""
from pack_rig_kit import box, curve, drum, group, puffs, rig, slide, spin, swell
from pack_rigs_ancient import legs, moving


def works_desk():
    """A wide desk under a wall of three screens showing the whole plant."""
    still = [*legs(0, 16, 2, 12, 7, "steel_rivet"), box(0, 7, 0, 16, 8.5, 12, "ceramic"), box(2, 8.5, 2, 9, 9.2, 6, "graphite"),
             drum("y", (13, 0, 4), 1.6, (8.5, 10), "green_rivet", sides=8), box(0, 0, 13, 16, 16, 15, "graphite")]
    for x0, x1, tex in ((.8, 5.2, "water"), (5.8, 10.2, "lamp_amber"), (10.8, 15.2, "froth")):
        still.append(box(x0, 9.5, 12.6, x1, 15, 13, tex, glow=True))
    cursor = [box(1.4, 10.2, 12.3, 2.2, 14, 12.6, "hot", glow=True)]
    sweep = slide((1, 0, 0), curve(3200, [(0, 0), (1600, 12.4), (3200, 0)]))
    return rig((1, 1, 1), group(still), moving(cursor, sweep))


def works_gate():
    """A short gantry gate with a barrier arm and a status lamp."""
    still = [box(0, 0, 5, 3, 16, 11, "cast_rivet"), box(13, 0, 5, 16, 16, 11, "cast_rivet"), box(0, 13, 6, 16, 16, 10, "steel_rivet"),
             box(3, 0, 5, 13, .8, 11, "steel"), box(.6, 9, 4.6, 2.4, 11, 5, "lamp_amber", glow=True), box(7, 14, 5.6, 9, 15, 6, "lamp_amber", glow=True)]
    arm = [box(3, 6, 7, 13, 7.4, 9, "brass"), box(5, 6.1, 6.8, 7, 7.3, 7, "graphite"), box(9, 6.1, 6.8, 11, 7.3, 7, "graphite")]
    lift = slide((0, 1, 0), curve(4000, [(0, 0), (800, 5), (3200, 5), (4000, 0)], ease=True))
    return rig((1, 1, 1), group(still), moving(arm, lift))


def gravity_press():
    """Four heavy columns holding a ram that falls on a dark anvil."""
    still = [box(1, 0, 1, 15, 4, 15, "graphite"), box(4, 4, 4, 12, 6, 12, "cast_rivet"), box(1, 13, 1, 15, 16, 15, "cast_rivet"),
             *[drum("y", (x, 0, z), 1.3, (4, 13), "bright", sides=8) for x in (3, 13) for z in (3, 13)],
             box(6, 1, .6, 10, 3, 1, "water", glow=True)]
    ram = [box(4.5, 9, 4.5, 11.5, 11.5, 11.5, "steel_rivet"), drum("y", (8, 0, 8), 1.8, (11.5, 15), "steel", sides=10)]
    stroke = slide((0, 1, 0), curve(1500, [(0, 0), (900, 1), (1100, -3), (1500, 0)]))
    return rig((1, 1, 1), group(still), moving(ram, stroke))


def dispatch_controller():
    """A cabinet with a slot rack and a turning signal dish on top."""
    still = [box(1, 0, 3, 15, 12, 13, "steel_rivet"), box(2, 1, 2.6, 14, 11, 3, "graphite"),
             *[box(3, y, 2.3, 9, y + 1, 2.6, "lamp_amber", glow=True) for y in (3, 5.5, 8)], box(10.5, 3, 2.3, 13, 9, 2.6, "water", glow=True),
             drum("y", (8, 0, 8), 1, (12, 14), "bright", sides=8)]
    dish = [drum("y", (8, 0, 8), 4, (14, 14.8), "ceramic", hollow=2.4, sides=14), box(4, 14, 7.5, 12, 14.6, 8.5, "bright"), box(7.4, 14.6, 7.4, 8.6, 16, 8.6, "green_rivet")]
    return rig((1, 1, 1), group(still), moving(dish, spin("y", (8, 0, 8), 2600)))


def field_buffer():
    """Three coil rings stacked round a glowing core."""
    at = (8, 0, 8)
    still = [box(2, 0, 2, 14, 2, 14, "cast_rivet"), box(2, 14, 2, 14, 16, 14, "cast_rivet"),
             *[box(x, 2, z, x + 1.5, 14, z + 1.5, "steel") for x in (2, 12.5) for z in (2, 12.5)],
             *[drum("y", at, 5.4, (y, y + 1.6), "bronze", hollow=3.6, sides=16) for y in (3.6, 7.2, 10.8)]]
    core = [drum("y", at, 2.2, (3, 13), "water", sides=10, glow=True)]
    return rig((1, 1, 1), group(still), group(core, when=("run",)), group([drum("y", at, 1, (2, 14), "graphite", sides=8)], when=["idle", "fault"]))


def anchor_body(rings, tex):
    at = (8, 0, 8)
    still = [box(0, 0, 0, 16, 3, 16, "graphite"), drum("y", at, 6, (3, 5), "cast_rivet", sides=16),
             *[box(x, 3, z, x + 2, 10, z + 2, "cast_rivet") for x in (1, 13) for z in (1, 13)],
             *[drum("y", at, 6.4 - k, (5 + 3 * k, 6 + 3 * k), tex, hollow=4.6 - k, sides=16) for k in range(rings)]]
    heart = [drum("y", at, 2.6, (7, 12), "soot", sides=8), drum("y", at, 2.8, (9, 10), "water", sides=8, glow=True)]
    return still, heart


def gravity_anchor():
    """A squat base clamping a dark mass that bobs in its ring."""
    still, heart = anchor_body(1, "bronze")
    bob = slide((0, 1, 0), curve(2800, [(0, 0), (1400, 2), (2800, 0)], ease=True))
    return rig((1, 1, 1), group(still), moving(heart, bob))


def gravity_anchor_t2():
    """The larger clamp with a second ring and a turning mass."""
    still, heart = anchor_body(2, "brass")
    heart.append(box(3.6, 11, 7.4, 12.4, 12, 8.6, "bright"))
    return rig((1, 1, 1), group(still), moving(heart, spin("y", (8, 0, 8), 1400)))


def helium_refrigerator_t6():
    """A frosted cold box with a compressor wheel and a dewar beside it."""
    at = (4.5, 0, 9)
    still = [box(1, 0, 3, 15, 1.5, 15, "cast_rivet"), drum("y", at, 3.4, (1.5, 13), "ceramic", sides=14), drum("y", at, 3.7, (10, 11), "steel", hollow=3, sides=14),
             drum("y", at, 1.4, (13, 15), "bright", sides=8), box(8.5, 1.5, 5, 15, 12, 14, "white"), box(9.5, 8, 4.6, 14, 11, 5, "graphite"),
             box(10.4, 9, 4.3, 12.4, 10, 4.6, "water", glow=True), box(6, 13.5, 8.5, 12, 14.5, 9.5, "bronze"), box(11, 12, 8.5, 12, 14, 9.5, "bronze")]
    fan = [drum("z", (11.8, 4.5, 4.5), 1, (3.8, 5), "cast", sides=8), box(9.4, 4, 4, 14.2, 5, 4.6, "bright"), box(11.3, 2.1, 4, 12.3, 6.9, 4.6, "bright")]
    return rig((1, 1, 1), group(still), moving(fan, spin("z", (11.8, 4.5, 4.5), 500)), *puffs((4.5, 15, 9), 4, 2, 3, 1.4, tex="puff"))


def sc_magnet():
    """A thick wound coil in a frosted jacket, held in a cradle."""
    at = (8, 8, 8)
    still = [box(2, 0, 3, 14, 2, 13, "steel_rivet"), box(2, 2, 6, 4, 6, 10, "steel"), box(12, 2, 6, 14, 6, 10, "steel"),
             drum("z", at, 6.6, (4, 5.5), "ceramic", hollow=3, sides=16), drum("z", at, 6.6, (10.5, 12), "ceramic", hollow=3, sides=16),
             drum("z", at, 5.8, (5.5, 10.5), "bronze", hollow=3, sides=16), drum("y", (8, 0, 8), 1.2, (13.8, 16), "bright", sides=8)]
    glow = [drum("z", at, 2.8, (7, 9), "water", hollow=2, sides=12, glow=True)]
    return rig((1, 1, 1), group(still), group(glow, swell(at, curve(1200, [(0, 1), (600, 1.12), (1200, 1)], ease=True)), when=("run",)))


def plant_terminal_beam():
    """A console with a slanted screen and a small emitter aimed across the floor."""
    still = [box(2, 0, 4, 14, 8, 13, "steel_rivet"), box(1, 8, 3, 15, 9.5, 14, "ceramic"), box(3, 9.5, 9, 13, 15, 11, "graphite"),
             box(3.8, 10.3, 8.7, 12.2, 14.2, 9, "lamp_amber", glow=True), drum("y", (13, 0, 5.5), 1.4, (9.5, 12), "cast_rivet", sides=10),
             box(12.2, 11, 2.4, 13.8, 12.6, 5.5, "bright"), box(12.6, 11.4, 2, 13.4, 12.2, 2.4, "hot", glow=True)]
    keys = [box(x, 9.5, 4, x + 1.6, 10, 7, "green_rivet") for x in (3, 5.4, 7.8)]
    return rig((1, 1, 1), group(still + keys))


ICONS = True  # items show the rig itself rather than the shared shell and emblem
RIGS = {make.__name__: make for make in (works_desk, works_gate, gravity_press, dispatch_controller, field_buffer, gravity_anchor,
                                          gravity_anchor_t2, helium_refrigerator_t6, sc_magnet, plant_terminal_beam)}
BLOCKS = {name: name for name in RIGS}
