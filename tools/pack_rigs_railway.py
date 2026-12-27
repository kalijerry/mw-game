"""The freight railway: standard track on its bed, the station house, and the gear that loads and unloads wagons.
Track runs north to south in its cell; it turns with the way it is placed. Masts and lamps beside the track
are trim, so trains and people pass them."""
from pack_rig_kit import box, drum, group, lamp, rig, trim

TONE, TRIM = "lamp_amber", "white"


def bed():
    """Ballast shoulder, sleepers and two rails, three sixteenths high."""
    out = [box(0, 0, 0, 16, 1, 16, "gray")]
    out += [box(1, 1, z, 15, 2, z + 2.5, "graphite") for z in (0.75, 6.75, 12.75)]
    out += [box(x, 2, 0, x + 1.5, 3.5, 16, "bright") for x in (3.5, 11)]
    return out


def track():
    return rig((1, 1, 1), group(bed()))


def signal():
    post = [box(0, 1, 7, 1.5, 14, 8.5, "graphite"), box(0, 10, 6, 2.5, 15.5, 9.5, "graphite"),
            box(2.5, 12.5, 7, 3, 14.5, 9, "red", glow=True), box(2.5, 10.5, 7, 3, 12.5, 9, "green", glow=True)]
    return rig((1, 1, 1), group(bed() + trim(post)))


def siding():
    marks = [box(x, 1, 0, x + 1.5, 2.2, 16, "hazard") for x in (0, 14.5)]
    return rig((1, 1, 1), group(bed() + marks))


def catenary():
    mast = [box(0, 1, 7, 1.5, 78, 8.5, "steel"), box(1.5, 72, 7.25, 9, 73.5, 8.25, "steel"),
            box(7.5, 68, 0, 8.5, 69, 16, "copper"), box(7.5, 69, 7.25, 8.5, 72, 8.25, "white")]
    return rig((1, 5, 1), group(bed() + trim(mast)))


def station():
    """A platform hut with a timetable board and a lamp. 1 x 2 x 1."""
    solids = [box(0, 0, 0, 16, 3, 16, "gray"), box(1, 3, 4, 15, 18, 15, "white"), box(0, 18, 2, 16, 21, 16, "red"),
              box(3, 3, 3.4, 7, 13, 4, "graphite"), box(8.5, 8, 3.4, 13.5, 15, 4, "screen", glow=True),
              box(0, 3, 0, 16, 3.6, 1, "hazard"), box(7.25, 21, 8, 8.75, 27, 9.5, "steel")]
    return rig((1, 2, 1), group(solids), lamp(8, 27, 9))


def chute():
    """A loading bin on legs with its spout over the near track. 1 x 3 x 1."""
    legs = [box(x, 0, z, x + 2, 26, z + 2, "steel") for x in (0, 14) for z in (0, 14)]
    bin_ = [box(0, 26, 0, 16, 44, 16, TONE), box(3, 20, 3, 13, 26, 13, "graphite"), box(6, 14, 6, 10, 20, 10, "gray")]
    return rig((1, 3, 1), group(legs + bin_))


def tippler():
    """Two big hoops that roll a wagon over into the pit. 3 x 3 x 1."""
    pit = [box(0, 0, 0, 48, 2, 16, "graphite"), box(4, 2, 2, 44, 3, 14, "hazard")]
    hoops = [drum("z", (24, 22, 0), 21, (z, z + 3), TONE, hollow=17, sides=16) for z in (1, 12)]
    feet = [box(x, 2, 1, x + 8, 10, 15, "steel") for x in (3, 37)]
    ties = [box(x, 21, 4, x + 3, 24, 12, "steel") for x in (4, 41)]
    return rig((3, 3, 1), group(pit + hoops + feet + ties))


def arm():
    """A standpipe with a jointed filling arm. 1 x 3 x 1."""
    solids = [box(0, 0, 0, 16, 2, 16, "gray"), drum("y", (8, 0, 11), 2.5, (2, 40), "steel", sides=12),
              box(7, 38, 0, 9, 40, 11, "copper"), box(7, 28, 0, 9, 38, 2, "copper"), box(5, 10, 8, 11, 16, 9, TONE)]
    return rig((1, 3, 1), group(solids))


def cold_dock():
    """An insulated shed door with chillers on top. 2 x 2 x 1."""
    solids = [box(0, 0, 0, 32, 3, 16, "gray"), box(1, 3, 6, 31, 26, 16, "white"), box(10, 3, 5, 22, 20, 6, "cyan"),
              box(3, 26, 7, 13, 31, 15, "vent_white"), box(19, 26, 7, 29, 31, 15, "vent_white"), box(24, 14, 5.4, 28, 18, 6, "screen", glow=True)]
    return rig((2, 2, 1), group(solids))


def portal(wide, high, tex, hoist):
    """A portal crane: two legs, a beam and a trolley holding its spreader or hook."""
    w, h = 16 * wide, 16 * high
    solids = [box(x, 0, z, x + 3, h - 6, z + 3, tex) for x in (0, w - 3) for z in (1, 12)]
    solids += [box(x, 0, 0, x + 3, 3, 16, "graphite") for x in (0, w - 3)]
    solids += [box(0, h - 6, z, w, h, z + 3, tex) for z in (1, 12)]
    mid = w / 2
    trolley = [box(mid - 6, h - 9, 3, mid + 6, h - 6, 13, "graphite"), box(mid - .5, h - 20, 7.5, mid + .5, h - 9, 8.5, "steel")]
    trolley += [box(mid - hoist, h - 23, 5, mid + hoist, h - 20, 11, TONE)]
    return rig((wide, high, 1), group(solids + trolley))


def box_crane():
    return portal(3, 4, "cyan", 10)


def gantry():
    return portal(3, 3, "red", 16)


def substation():
    """A transformer in a fenced yard with three bushings. 2 x 2 x 1."""
    solids = [box(0, 0, 0, 32, 2, 16, "gray"), box(5, 2, 3, 27, 18, 13, "steel")]
    solids += [box(x, 4, 1, x + 1.5, 16, 3, "graphite") for x in range(7, 26, 3)]
    solids += [drum("y", (x, 0, 8), 1.6, (18, 27), "copper", "white", sides=10) for x in (10, 16, 22)]
    solids += [box(x, 2, z, x + 1, 14, z + 1, TRIM) for x in (0, 31) for z in (0, 15)]
    solids += [box(0, 12, z, 32, 13, z + .6, TRIM) for z in (0, 15.4)]
    return rig((2, 2, 1), group(solids))


RIGS = {"rail_track": track, "rail_signal": signal, "rail_siding": siding, "rail_catenary": catenary,
        "rail_station": station, "rail_chute": chute, "rail_tippler": tippler, "rail_arm": arm,
        "rail_cold_dock": cold_dock, "rail_box_crane": box_crane, "rail_gantry": gantry, "rail_substation": substation}
BLOCKS = {name: name for name in RIGS}
CELLS = "shape"
