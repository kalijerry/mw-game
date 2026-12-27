"""Heavy haul: the slab road and steel deck, channel buoys, the loading yard, the setting-down pad,
assembly jigs and two cranes. Road surfaces fill the lower part of their cell so loads roll over them."""
from pack_rig_kit import box, drum, group, lamp, rig, trim


def road():
    solids = [box(0, 0, 0, 16, 3, 16, "gray")]
    solids += [box(x, 3, 0, x + 1, 3.4, 16, "hazard") for x in (1, 14)]
    return rig((1, 1, 1), group(solids))


def deck():
    solids = [box(0, 0, 0, 16, 1.5, 16, "steel"), box(0, 1.5, 0, 16, 3, 16, "graphite")]
    solids += [box(x, 3, 0, x + 1, 3.5, 16, "bright") for x in (2, 13)]
    return rig((1, 1, 1), group(solids))


def buoy():
    solids = [drum("y", (8, 0, 8), 4, (0, 6), "red", sides=12), box(7.25, 6, 7.25, 8.75, 14, 8.75, "white")]
    return rig((1, 1, 1), group(solids), lamp(8, 14, 8))


def yard():
    """A site hut with a measuring arch. 1 x 2 x 1."""
    solids = [box(0, 0, 0, 16, 3, 16, "gray"), box(2, 3, 6, 14, 17, 14, "white"), box(1, 17, 5, 15, 20, 15, "red"),
              box(5, 3, 5.4, 9, 13, 6, "graphite")]
    solids += [box(x, 3, 1, x + 1.5, 28, 2.5, "lamp_amber") for x in (0, 14.5)]
    solids += [box(0, 28, 1, 16, 30, 2.5, "lamp_amber"), box(5, 24, 1.2, 11, 28, 2.2, "screen", glow=True)]
    return rig((1, 2, 1), group(solids))


def pad():
    solids = [box(0, 0, 0, 16, 2, 16, "graphite")]
    solids += [box(x, 2, z, x + 4, 7, z + 4, "steel") for x in (1, 11) for z in (1, 11)]
    solids += [box(x, 2, z, x + 1.5, 2.6, z + 1.5, "hazard") for x in (0, 14.5) for z in (0, 14.5)]
    return rig((1, 1, 1), group(solids))


def jig():
    solids = [box(x, 0, 2, x + 2, 12, 14, "steel") for x in (1, 13)]
    solids += [box(1, 12, 4, 15, 14, 12, "lamp_amber")]
    return rig((1, 1, 1), group(solids))


def mast(high, tex):
    """A mast with its jib stowed upright alongside, so the still body keeps to its one cell."""
    h = 16 * high
    solids = [box(0, 0, 0, 16, 4, 16, "graphite"), box(6, 4, 6, 10, h - 2, 10, tex)]
    solids += [box(x, 4, 7.5, x + 1, 14, 8.5, "steel") for x in (1, 14)]
    jib = [box(7, 14, 2, 9, h - 2, 4, tex), box(7, h - 4, 2, 9, h - 2, 8, "steel"),
           box(7.5, h - 14, 0.5, 8.5, h - 4, 1.5, "graphite"), box(6, h - 18, 0, 10, h - 14, 2, "bright")]
    return rig((1, high, 1), group(solids + trim(jib)))


def crane():
    return mast(4, "lamp_amber")


def crane_heavy():
    return mast(6, "red")


RIGS = {"haul_road": road, "haul_deck": deck, "haul_buoy": buoy, "haul_yard": yard, "haul_pad": pad,
        "haul_jig": jig, "haul_crane": crane, "haul_crane_heavy": crane_heavy}
BLOCKS = {name: name for name in RIGS}
CELLS = "shape"
