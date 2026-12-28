"""The tether's ground anchor: a footing that holds the cable and the drum that pays it out."""
from pack_rig_kit import box, drum, group, lamp, rig, spin
from pack_rigs_works import RUN

ICONS = True  # read once icons are drawn from rigs


def tether_anchor_t6():
    """A heavy footing with four braced legs, a winch drum and the cable rising from its middle."""
    footing = [box(0, 0, 0, 16, 2, 16, "stone"), box(1, 2, 1, 15, 3, 15, "steel_rivet")]
    legs = [box(x, 3, z, x + 2.5, 9, z + 2.5, "cast_rivet") for x in (1.5, 12) for z in (1.5, 12)]
    collar = [box(3, 9, 3, 13, 10.5, 13, "hazard"), drum("y", (8, 0, 8), 2.5, (10.5, 13), "bright", sides=12), box(7.4, 3, 7.4, 8.6, 16, 8.6, "graphite")]
    winch = [drum("x", (0, 6, 4), 2.4, (4.5, 11.5), "coil", "cast", sides=12), box(3.8, 3, 3, 4.8, 8, 5, "cast"), box(11.2, 3, 3, 12.2, 8, 5, "cast")]
    reel = [drum("x", (0, 6, 12), 2.4, (4.5, 11.5), "graphite", "cast", sides=12), box(3.8, 3, 11, 4.8, 8, 13, "cast"), box(11.2, 3, 11, 12.2, 8, 13, "cast")]
    turning = [drum("x", (0, 6, 4), 1, (11.5, 13.5), "bright", sides=8), box(13.5, 5, 3.6, 14.5, 9, 4.4, "hazard")]
    return rig((1, 1, 1), group(footing + legs + collar + winch + reel), group(turning, spin("x", (13, 6, 4), 1200), when=RUN),
               group(turning, when=["idle", "fault"]), *lamp(14, 3, 14))


def tether_cable():
    """One segment's worth of cable: a thin ribbon sixteen blocks tall with a collar where segments join."""
    ribbon = [box(7, 0, 7.6, 9, 256, 8.4, "graphite"), box(7.8, 0, 7.4, 8.2, 256, 8.6, "steel")]
    return rig((1, 16, 1), group(ribbon + [box(6.4, 0, 6.8, 9.6, 2, 9.2, "bright")]))


def tether_cable_core():
    """The same segment with a copper core showing along the middle of the ribbon."""
    ribbon = [box(7, 0, 7.6, 9, 256, 8.4, "graphite"), box(7.8, 0, 7.4, 8.2, 256, 8.6, "coil")]
    return rig((1, 16, 1), group(ribbon + [box(6.4, 0, 6.8, 9.6, 2, 9.2, "hazard")]))


def tether_climber_car():
    """The climber: two clamping frames around the ribbon, drive wheels and a lamp on each side."""
    frames = [box(x, y, z, x + 14, y + 3, z + 4, "hazard") for y in (20, 40) for z in (10, 34) for x in (17,)]
    posts = [box(x, 20, z, x + 3, 43, z + 3, "cast_rivet") for x in (17, 28) for z in (10, 35)]
    wheels = [drum("x", (0, y, z), 3.5, (20, 28), "coil", "cast", sides=10) for y in (27, 37) for z in (19.5, 28.5)]
    motors = [box(10, 24, 18, 17, 40, 30, "steel_rivet"), box(31, 24, 18, 38, 40, 30, "steel_rivet")]
    return rig((3, 3, 3), group(frames + posts + wheels + motors), *lamp(24, 45, 11))


def tether_climber_pod():
    """The cargo pod hung under the frames."""
    pod = [drum("y", (24, 0, 36), 9, (2, 18), "bright", "steel_rivet", sides=12), box(15, 8, 28, 33, 10, 45, "hazard")]
    return rig((3, 3, 3), group(pod + [box(22, 18, 34, 26, 20, 38, "cast")]))


def tether_waystation():
    """A passing station: a railed deck around the ribbon with a siding where the descending car steps aside."""
    deck = [box(0, 8, z, 112, 11, z + 8, "steel_rivet") for z in (0, 104)]
    deck += [box(x, 8, 8, x + 8, 11, 104, "steel_rivet") for x in (0, 104)]
    rails = [box(0, 11, z, 112, 12, z + 1, "hazard") for z in (0, 111)]
    posts = [box(x, 0, z, x + 3, 32, z + 3, "cast_rivet") for x in (0, 109) for z in (0, 109)]
    siding = [box(103, 0, z, 106, 32, z + 3, "bright") for z in (48, 61)]
    ties = [box(64, 8, z, 104, 10, z + 2, "cast") for z in (24, 86)]
    return rig((7, 2, 7), group(deck + rails + posts + siding + ties), *lamp(4, 34, 4), *lamp(108, 34, 108))


def tether_dock_section():
    """One pressurised section of the orbital depot: a drum with end hatches and a solar wing on each side."""
    hull = [drum("x", (0, 24, 24), 11, (6, 42), "bright", "steel_rivet", sides=12)]
    hatches = [drum("x", (0, 24, 24), 6, (x, x + 4), "hazard", "cast", sides=10) for x in (2, 42)]
    wings = [box(10, 23, z, 38, 25, z + 11, "graphite") for z in (0, 37)]
    ribs = [box(x, 12, 12, x + 2, 36, 36, "cast_rivet") for x in (14, 32)]
    return rig((3, 3, 3), group(hull + hatches + wings + ribs), *lamp(24, 37, 24))


def tether_dock_hub():
    """The finished depot: a corridor ring joining the four sections, held on a neck above the cable end."""
    ring = [box(16, 48, z, 160, 56, z + 10, "steel_rivet") for z in (16, 150)]
    ring += [box(x, 48, 26, x + 10, 56, 150, "steel_rivet") for x in (16, 150)]
    masts = [box(x, 56, z, x + 4, 88, z + 4, "bright") for x in (19, 153) for z in (19, 153)]
    bands = [box(16, 56, z, 160, 57, z + 2, "hazard") for z in (16, 158)]
    spokes = [box(26, 49, 85, 150, 53, 91, "cast_rivet"), box(85, 49, 26, 91, 53, 150, "cast_rivet")]
    neck = [box(84, 0, 84, 92, 49, 92, "cast_rivet"), box(78, 44, 78, 98, 56, 98, "bright")]
    return rig((11, 6, 11), group(ring + masts + bands + spokes + neck), *lamp(20, 90, 20), *lamp(154, 90, 154))


def tether_girder_load():
    """The seamless ring girder slung flat under the climber, with four straps up to its frames."""
    ring = [box(4, 2, z, 108, 14, z + 12, "coil") for z in (4, 96)]
    ring += [box(x, 2, 16, x + 12, 14, 96, "coil") for x in (4, 96)]
    straps = [box(x, 14, z, x + 3, 30, z + 3, "cast") for x in (38, 71) for z in (38, 71)]
    spokes = [box(16, 13, 54, 96, 16, 58, "hazard"), box(54, 13, 16, 58, 16, 96, "hazard")]
    return rig((7, 2, 7), group(ring + straps + spokes))


LOOSE = ("tether_dock_section", "tether_dock_hub", "tether_girder_load", "tether_cable", "tether_cable_core", "tether_climber_car", "tether_climber_pod", "tether_waystation")
RIGS = {"tether_dock_section": tether_dock_section, "tether_dock_hub": tether_dock_hub,
        "tether_girder_load": tether_girder_load,
        "tether_anchor_t6": tether_anchor_t6, "tether_cable": tether_cable, "tether_cable_core": tether_cable_core,
        "tether_climber_car": tether_climber_car, "tether_climber_pod": tether_climber_pod,
        "tether_waystation": tether_waystation}
BLOCKS = {"tether_anchor_t6": "tether_anchor_t6"}
