"""Final assembly ahead of a station launch: the fairing jig, the avionics bench, the turbopump rig and the
desk that books launch windows. One block is about a metre."""
from pack_rig_kit import box, drum, group, spin
from pack_rigs_chip import RUN, console
from pack_rigs_composite import STILL, made


def fairing_jig():
    """Two half shells hinged over a cradle. 4 x 4 x 3."""
    solids = [box(4, 4, 8, 60, 8, 40, "gray"), drum("y", (20, 0, 24), 12, (8, 44), "white", "steel_rivet", sides=16),
              drum("y", (20, 0, 24), 7, (44, 58), "white", sides=12), box(40, 8, 20, 44, 56, 28, "steel"),
              *console(46, 16, 40)]
    clamp = [box(32, 30, 22, 40, 34, 26, "brass")]
    return made((4, 4, 3), solids, group(clamp, when=RUN), group(clamp, when=STILL))


def avionics_bench():
    """A clean bench with an open instrument drum and a probe arm. 4 x 3 x 2."""
    solids = [box(4, 14, 6, 60, 18, 26, "white"), *[box(x, 0, z, x + 3, 14, z + 3, "steel") for x in (6, 55) for z in (8, 21)],
              drum("y", (20, 0, 16), 8, (18, 30), "board", "steel_rivet", sides=14), *console(42, 12, 26)]
    probe = [box(30, 30, 14, 32, 44, 17, "steel"), box(21, 42, 14, 32, 44, 17, "brass")]
    return made((4, 3, 2), solids, group(probe, when=RUN), group(probe, when=STILL))


def pump_rig():
    """A turbopump clamped on a stand with its wheel turning. 3 x 3 x 3."""
    solids = [box(4, 4, 8, 44, 8, 40, "gray"), box(20, 8, 26, 28, 30, 34, "steel"),
              drum("z", (24, 28, 0), 10, (14, 26), "cast_rivet", sides=16),
              drum("y", (10, 0, 24), 4, (8, 36), "copper", sides=10), *console(34, 14, 40)]
    wheel = [drum("z", (24, 28, 0), 6, (10, 14), "brass", sides=10), box(23, 22, 9.4, 25, 34, 10, "steel")]
    return made((3, 3, 3), solids, group(wheel, spin("z", (24, 28, 12), 20), when=RUN), group(wheel, when=STILL))


def window_desk():
    """A desk with a plotting board and a clock lamp. 3 x 2 x 2."""
    solids = [box(4, 10, 8, 44, 14, 26, "brass"), *[box(x, 0, 10, x + 3, 10, 13, "steel") for x in (6, 39)],
              box(8, 14, 22, 40, 30, 25, "board"), *console(28, 8, 26)]
    lamps = [box(x, 26, 21.4, x + 3, 28, 22, "lamp_amber", glow=True) for x in (12, 22, 32)]
    return made((3, 2, 2), solids, group(lamps))


RIGS = {"stw_fairing_jig": fairing_jig, "stw_avionics_bench": avionics_bench,
        "stw_pump_rig": pump_rig, "stw_window_desk": window_desk}
BLOCKS = {name: name for name in RIGS}
