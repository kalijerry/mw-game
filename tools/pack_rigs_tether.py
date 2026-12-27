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


RIGS = {"tether_anchor_t6": tether_anchor_t6}
BLOCKS = {"tether_anchor_t6": "tether_anchor_t6"}
