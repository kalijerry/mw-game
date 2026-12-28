"""Overhead line pieces: three kinds of tower section and the three units of a line bay. Each is one block.

Tower sections stack into a taller tower, so their legs run the whole height of the block."""
from pack_rig_kit import box, drum, group, rig


def legs(thick):
    """Four corner posts with two horizontal rings tying them together."""
    far = 14 - thick
    posts = [box(x, 0, z, x + thick, 16, z + thick, "steel") for x in (2, far) for z in (2, far)]
    ties = [box(*spot, "steel_rivet")
            for y in (3, 11)
            for spot in ((2, y, 2, 14, y + 2, 3.5), (2, y, 12.5, 14, y + 2, 14),
                         (2, y, 3.5, 3.5, y + 2, 12.5), (12.5, y, 3.5, 14, y + 2, 12.5))]
    return posts + ties


def strings(spots):
    """Short porcelain insulator strings hanging under an arm."""
    return [part for x, z in spots
            for part in (drum("y", (x, 0, z), 1.6, (9, 10.5), "white", sides=8),
                         drum("y", (x, 0, z), 1.6, (11.2, 12.7), "white", sides=8),
                         drum("y", (x, 0, z), .5, (8, 13), "graphite", sides=6))]


def straight():
    """A tangent tower: one crossarm, the strings hanging straight down."""
    arm = box(0, 13, 6.5, 16, 15, 9.5, "gray")
    return rig((1, 1, 1), group(legs(2) + [arm] + strings([(1.5, 8), (14.5, 8)])))


def corner():
    """An angle tower: crossarms both ways."""
    arms = [box(0, 13, 6.5, 16, 15, 9.5, "gray"), box(6.5, 13, 0, 9.5, 15, 16, "gray")]
    return rig((1, 1, 1), group(legs(2.5) + arms + strings([(1.5, 8), (14.5, 8), (8, 1.5), (8, 14.5)])))


def terminal():
    """A dead end tower: heavy legs, two arms and the strings pulled out level."""
    arms = [box(0, y, 6.5, 16, y + 2, 9.5, "hazard") for y in (8, 14)]
    pull = [part for x in (2.5, 13.5)
            for part in (drum("z", (x, 11, 0), 1.6, (9.5, 11), "white", sides=8),
                         drum("z", (x, 11, 0), 1.6, (12, 13.5), "white", sides=8),
                         drum("z", (x, 11, 0), .5, (8, 16), "graphite", sides=6))]
    return rig((1, 1, 1), group(legs(3) + arms + pull))


def line_bay():
    """The gantry the line lands on: two columns, a beam and three strings."""
    solids = [box(0, 0, 0, 16, 3, 16, "gray"), box(1, 3, 6, 4, 16, 10, "steel"), box(12, 3, 6, 15, 16, 10, "steel"),
              box(1, 13, 6, 15, 16, 10, "steel_rivet"), *strings([(6, 8), (8, 8), (10, 8)])]
    return rig((1, 1, 1), group(solids))


def switch():
    """A switchgear cabinet: a steel box with two doors and indicator lamps."""
    solids = [box(0, 0, 0, 16, 2, 16, "graphite"), box(2, 2, 2, 14, 15, 14, "white"), box(1.5, 15, 1.5, 14.5, 16, 14.5, "gray"),
              box(3, 3, 1.4, 7.6, 14, 2, "gray"), box(8.4, 3, 1.4, 13, 14, 2, "gray"),
              box(6.4, 8, .8, 7.2, 10, 1.4, "graphite"), box(8.8, 8, .8, 9.6, 10, 1.4, "graphite")]
    lamps = [box(4, 11.5, 1, 5.5, 13, 1.4, "lamp_amber", glow=True), box(10.5, 11.5, 1, 12, 13, 1.4, "lamp_green", glow=True)]
    return rig((1, 1, 1), group(solids + lamps))


def transformer():
    """An oil filled transformer: a tank, cooling fins on both sides and three bushings on the lid."""
    solids = [box(0, 0, 1, 16, 2, 15, "graphite"), box(4, 2, 3, 12, 11, 13, "gray"), box(3.5, 11, 2.5, 12.5, 12, 13.5, "steel")]
    fins = [box(x, 3, z, x + 2.6, 10, z + 1, "steel") for x in (.8, 12.6) for z in (3.5, 6, 8.5, 11)]
    bushings = [part for x in (5.5, 8, 10.5)
                for part in (drum("y", (x, 0, 8), 1.2, (12, 13.2), "white", sides=8),
                             drum("y", (x, 0, 8), .7, (13.2, 14), "white", sides=8),
                             drum("y", (x, 0, 8), 1.1, (14, 15), "white", sides=8),
                             drum("y", (x, 0, 8), .4, (15, 16), "copper", sides=6))]
    return rig((1, 1, 1), group(solids + fins + bushings))


def rod(cells, tex, glow=False):
    """One piece of wire lying along x, placed by the client between the towers."""
    return rig((cells, 1, 1), group([box(0, 7.4, 7.4, cells * 16, 8.6, 8.6, tex, glow=glow)]))


def grid_wire():
    return rod(2, "graphite")


def grid_wire_far():
    return rod(4, "graphite")


def grid_wire_cut():
    """The loose end of a broken span, lit so it stands out."""
    return rod(1, "lamp_amber", glow=True)


LOOSE = ("grid_wire", "grid_wire_far", "grid_wire_cut")
RIGS = {"grid_wire": grid_wire, "grid_wire_far": grid_wire_far, "grid_wire_cut": grid_wire_cut,
        "line_tower_straight_t4": straight, "line_tower_corner_t4": corner, "line_tower_terminal_t4": terminal,
        "line_bay_t4": line_bay, "bay_switch_t4": switch, "bay_transformer_t4": transformer}
BLOCKS = {name: name for name in RIGS if name not in LOOSE}
CELLS = "shape"
