"""Steam-age machine tools, one block each, told apart by outline: the milling machine is a heavy knee-and-column with a
fat toothed cutter, the drill is a tall thin post over a round table, the surface grinder is a long bed under a big wheel."""
from pack_rig_kit import box, curve, drum, gear, group, lamp, rig, slide, sparks, spin, wheel

RUN = ["run"]
AT_WORK = ["run", "idle"]
# 一级、二级只换颜色和饰件，轮廓按工种分。
FIRST, SECOND = ("green", "cast_rivet", "brass"), ("cast", "steel_rivet", "red")


def both(solids, *ops):
    """A moving part that stays in place, still, when the machine is not working."""
    return [group(solids, *ops, when=RUN), group(solids, when=["idle", "fault"])]


def knee_mill(frame, casting, trim):
    """A column at the back holds an arm with the cutter; the table slides left and right under it."""
    z = 7
    still = group([
        box(2, 0, 2, 14, 1.6, 15, casting), box(4, 1.6, 9.4, 12, 14, 15, frame), box(5, 14, 4, 11, 16, 14, frame), box(5.6, 9.6, 5, 10.4, 14, 9, casting),
        box(5, 1.6, 4.6, 11, 6, 9.4, frame), box(3.4, 3, 3.6, 4.4, 4.2, 5, trim), box(4.4, 16, 8, 11.6, 16.6, 12, trim),
    ])
    table = [box(.6, 6, 3.4, 15.4, 7.4, 10.6, "steel_rivet"), box(.6, 7.4, 5, 15.4, 7.8, 5.6, "soot"), box(.6, 7.4, 8.4, 15.4, 7.8, 9, "soot"),
             box(5.6, 7.8, 5.4, 10.4, 9, 8.8, "bright"), *wheel("x", (0, 6.6, z), 2, (-1, 0), trim, trim, 4, hub=.6, thick=.6, sides=10)]
    cutter = [drum("y", (8, 0, z), .9, (8.6, 9.8), "bright", sides=8), *gear("y", (8, 0, z), 2.6, (9, 10), "steel", 8, 1)]
    feed = slide((1, 0, 0), curve(5, [(0, -1.4), (3.6, 1.4), (5, -1.4)]))
    return rig((1, 1, 1), still, both(table, feed), both(cutter, spin("y", (8, 0, z), .7)), lamp(12.8, 14, 12.6))


def pillar_drill(frame, casting, trim):
    """A thin round pillar, a round table and a long bit that plunges; the belt pulleys sit on top."""
    z = 6
    still = group([
        box(3, 0, 1.6, 13, 1.4, 14, casting), drum("y", (8, 0, 12), 1.5, (1.4, 16), "bright", sides=12), drum("y", (8, 0, 12), 2.2, (1.4, 3), frame, sides=12),
        box(7, 5, 7, 9, 6.2, 12, casting), drum("y", (8, 0, z), 3.6, (6, 7), "steel_rivet", sides=16),
        box(5.6, 11.6, 4, 10.4, 15, 13.6, frame), box(6, 9.8, 4.4, 10, 11.6, 7.6, casting), box(5, 15, 4, 11, 15.6, 14, casting),
    ])
    pulleys = [drum("y", (8, 0, z), 2.2, (15.6, 17), trim, sides=14), drum("y", (8, 0, 12), 1.5, (15.6, 17), trim, sides=12)]
    belt = group([box(5.8, 16, 6, 6.3, 16.6, 12, "leather"), box(9.7, 16, 6, 10.2, 16.6, 12, "leather")])
    plunge = slide((0, -1, 0), curve(3, [(0, 0), (1.6, 2.2), (2, 2.2), (2.6, 0), (3, 0)]))
    quill = [drum("y", (8, 0, z), 1, (9, 10), "bright", sides=10), drum("y", (8, 0, z), .45, (7.2, 9), "steel", sides=6),
             box(7.3, 8, z - .15, 8.7, 8.4, z + .15, "steel")]
    handle = group([box(10.4, 12.8, 6, 13.6, 13.4, 6.6, "bright"), box(13, 12.3, 5.6, 14.4, 13.9, 7, trim)])
    return rig((1, 1, 1), still, both(pulleys, spin("y", (8, 0, z), 1.1)), belt,
               [group(quill, spin("y", (8, 0, z), .5), plunge, when=RUN), group(quill, when=["idle", "fault"])], handle, lamp(2.6, 1.4, 12.4))


def surface_grinder(frame, casting, trim):
    """A long low bed with the work running to and fro under a big guarded wheel."""
    axis = (8, 11.2, 8)
    still = group([
        box(1, 0, 3, 15, 4.6, 13, casting), box(.4, 4.6, 3.4, 15.6, 5.4, 12.6, frame), box(5, 0, 11.4, 11, 14, 15.6, frame),
        box(6, 12.4, 8, 10, 14.6, 11.4, casting),
        box(5.6, 15.2, 4.4, 10.4, 16.4, 11.6, trim), box(5.6, 11.2, 11.4, 10.4, 15.2, 12.4, trim),
        box(12.4, 4.6, 12.6, 15, 9, 15.4, "bright"), box(10.6, 8.4, 9, 13, 9, 9.6, "copper"),
    ])
    disc = [drum("x", axis, 4, (6.8, 9.2), "graphite", "soot", sides=16), drum("x", axis, 1.4, (6.2, 9.8), "bright", sides=8)]
    bed = [box(1.6, 5.4, 5, 9.4, 6.4, 11, "steel_rivet"), box(2.4, 6.4, 6, 8.4, 7.2, 10, "bright")]
    stroke = slide((1, 0, 0), curve(2, [(0, 0), (1, 5), (2, 0)], ease=True))
    return rig((1, 1, 1), still, both(disc, spin("x", axis, .5)), both(bed, stroke), sparks((8, 7.4, 8), .5, .05, 5), lamp(2.4, 4.6, 4.4))


MAKERS = {"knee_mill": knee_mill, "pillar_drill": pillar_drill, "surface_grinder": surface_grinder}
RIGS = {f"{name}_{grade}": lambda make=make, look=look: make(*look) for name, make in MAKERS.items() for grade, look in (("g1", FIRST), ("g2", SECOND))}
BLOCKS = {f"{block}_{grade}": f"{name}_{grade}" for block, name in (("mill", "knee_mill"), ("drill", "pillar_drill"), ("grinder", "surface_grinder"))
          for grade in ("g1", "g2")}
ICONS = True
