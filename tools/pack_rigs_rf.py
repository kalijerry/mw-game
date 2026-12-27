"""Compound semiconductors and radio: the arsenic line, six antennas, the console and the remote terminal.

Band reads from the collar colour; whips are one cell, dishes are a wider bowl on a post."""
from pack_rig_kit import box, drum, group, rig
from pack_rigs_works import RUN

BAND = {"low": "copper", "mid": "cyan", "high": "violet"}


def whip(band):
    """A mast on a foot; the higher the band, the shorter and busier the elements."""
    count = {"low": 1, "mid": 2, "high": 4}[band]

    def make():
        still = [box(5, 0, 5, 11, 2, 11, "graphite"), drum("y", (8, 0, 8), 1, (2, 15), "steel_rivet", sides=8),
                 drum("y", (8, 0, 8), 2, (2, 4), BAND[band], sides=10)]
        still += [box(8 - 6 + k, 13 - 2.5 * k, 7.5, 8 + 6 - k, 13.6 - 2.5 * k, 8.5, "bright") for k in range(count)]
        return rig((1, 1, 1), group(still), group([box(7, 15, 7, 9, 16, 9, "hot", glow=True)], when=RUN))
    return make


def dish(band):
    def make():
        still = [box(3, 0, 3, 13, 3, 13, "cast_rivet"), box(7, 3, 9, 9, 8, 11, "steel"),
                 drum("z", (8, 9, 0), 7, (8, 10), "bright", "steel_rivet", sides=16),
                 box(7.5, 8.5, 2, 8.5, 9.5, 8, "graphite"), box(6.5, 7.5, 1, 9.5, 10.5, 3, BAND[band])]
        return rig((1, 1, 1), group(still), group([box(7, 8, .6, 9, 10, 1, "hot", glow=True)], when=RUN))
    return make


def cabinet(front, top="steel"):
    def make():
        still = [box(1, 0, 2, 15, 14, 15, "steel_rivet", up=top), box(2, 1, 1, 14, 13, 2, "cast"), *front]
        return rig((1, 1, 1), group(still), group([box(11, 11, .6, 13, 12, 1, "green", glow=True)], when=RUN))
    return make


def tank(liquid):
    def make():
        still = [box(1, 0, 1, 15, 3, 15, "stone"), box(2, 3, 2, 14, 12, 14, "graphite", up=liquid),
                 box(1, 11, 1, 15, 13, 3, "steel_rivet"), box(1, 11, 13, 15, 13, 15, "steel_rivet"),
                 drum("y", (13, 0, 13), 1.5, (13, 16), "steel", sides=8)]
        return rig((1, 1, 1), group(still), group([box(6, 12, 6, 10, 12.4, 10, "lamp_amber", glow=True)], when=RUN))
    return make


def furnace(height, shell):
    def make():
        end = 16 * height
        still = [box(1, 0, 1, 15, 4, 15, "graphite"), drum("y", (8, 0, 8), 6, (4, end - 4), shell, "cast", sides=16),
                 drum("y", (8, 0, 8), 1.5, (end - 4, end), "bright", sides=8)]
        glow = [box(6, 9, 1.4, 10, 13, 2, "hot", glow=True)]
        return rig((1, height, 1), group(still), group(glow, when=RUN))
    return make


def saw():
    still = [box(1, 0, 1, 15, 7, 15, "cast_rivet"), box(2, 7, 2, 4, 15, 4, "steel"), box(12, 7, 2, 14, 15, 4, "steel"),
             drum("x", (0, 12, 8), 2.5, (3, 13), "bright", sides=12), box(5, 7, 6, 11, 9, 10, "dull")]
    return rig((1, 1, 1), group(still), group([box(4, 9.4, 7.6, 12, 9.8, 8.4, "cyan", glow=True)], when=RUN))


RIGS = {
    "soot_leacher": tank("water"),
    "arsenic_fixer": tank("stone"),
    "gaas_puller": furnace(2, "steel_rivet"),
    "epitaxy_reactor": furnace(1, "bright"),
    "gaas_saw": saw,
    "rf_bench": cabinet([box(4, 6, .6, 10, 11, 1, "screen"), box(11, 4, .6, 13, 6, 1, "brass")], "board"),
    **{f"antenna_{b}": whip(b) for b in BAND},
    **{f"dish_{b}": dish(b) for b in BAND},
    "radio_console": cabinet([box(3, 7, .6, 9, 12, 1, "screen"), box(3, 3, .6, 13, 5, 1, "brass")]),
    "radio_terminal": cabinet([box(3, 3, .6, 8, 8, 1, "cyan"), box(10, 3, .6, 13, 8, 1, "graphite")]),
}
BLOCKS = {name: name for name in RIGS}
