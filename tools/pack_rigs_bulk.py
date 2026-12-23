"""Bulk furnaces: what the hollow casing of 7 x 6 x 9 turns into once it is built up.
The controller stands at the bottom of the front, in the middle, where the desk is."""
import math

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, shown, slide, sparks, spin, swell, swing
from pack_rigs_chip import cabinet
from pack_rigs_heavy import desk
from pack_rigs_power import pulse

RUN = ["run"]
SIZE = (7, 6, 9)
W, H, D = (16 * n for n in SIZE)
MID = 56


def _pigs(x, y, z0, z1, period, count=6, axis=2, tex="hot"):
    """Cast bars riding a belt; each cools out of sight at the end."""
    way = [0, 0, 0]
    way[axis] = 1
    out = []
    for k in range(count):
        at = [x, y + 1.5, z0 + 2] if axis == 2 else [z0 + 3, y + 1.5, x]
        half = (5, 1.5, 2) if axis == 2 else (2, 1.5, 4)
        bar = box(*[at[i] - half[i] for i in range(3)], *[at[i] + half[i] for i in range(3)], tex, glow=True)
        phase = period * k / count
        out.append(group([bar], slide(way, curve(period, [(0, 0), (period, z1 - z0 - 6)], phase=phase)), swell(at, curve(period, [(0, 0), (.3, 1), (period - .3, 1), (period, 0)], phase=phase)), when=RUN))
    return out


def hearth_hall():
    """A long brick hearth under a sprung roof: hoppers feed it from above, flame runs its length, metal taps at the front."""
    x0, x1, z0, z1 = 14, 98, 30, 122
    still = [
        box(0, 0, 0, W, 1.6, D, "stone"), box(0, 1.6, 13, W, 2, 14.4, "hazard"),
        # hearth walls on a plinth, front wall with the tap hole
        box(x0 - 2, 1.6, z0 - 2, x1 + 2, 8, z1 + 2, "stone"), box(x0, 8, z0, x0 + 8, 44, z1, "brick"), box(x1 - 8, 8, z0, x1, 44, z1, "brick"), box(x0, 8, z1 - 8, x1, 56, z1, "brick"), box(x0, 8, z0, MID - 7, 44, z0 + 8, "brick"), box(MID + 7, 8, z0, x1, 44, z0 + 8, "brick"), box(MID - 7, 26, z0, MID + 7, 44, z0 + 8, "brick"), box(x0 + 8, 8, z0 + 8, x1 - 8, 15, z1 - 8, "brick"),
        box(x0 + 8, 15, z0 + 8, x1 - 8, 17, z1 - 8, "hot", glow=True),
        # roof in five courses
        *[box(x0 + a, 44 + b, z0, x1 - a, 50 + b, z1, "brick") for a, b in ((-1, 0), (5, 5), (13, 9), (24, 12))],
        # buckstays with tie rods over the roof
        *[box(x, 1.6, z, x + 4, 66, z + 5, "cast_rivet") for x in (x0 - 5, x1 + 1) for z in (34, 56, 78, 100)], *[drum("x", (0, 63, z + 2.5), 1.4, (x0 - 6, x1 + 6), "steel", sides=8) for z in (34, 56, 78, 100)],
        # peep doors down both sides
        *[box(x, 20, z, x + 2, 34, z + 12, "cast") for x in (x0 - 1.4, x1 - .6) for z in (42, 64, 86)], *[box(x, 24, z + 3, x + .8, 30, z + 9, "fire", glow=True) for x in (x0 - 2, x1 + 1.2) for z in (42, 64, 86)],
        # front: two posts, a lintel, one wide fire door and the gas valves beside the tap hole
        *[box(x, 1.6, z0 - 4, x + 5, 58, z0, "cast_rivet") for x in (18, 89)], box(16, 48, z0 - 3.4, 96, 53, z0, "cast_rivet"), box(25, 16, z0 - 2, 47, 36, z0, "cast"), box(28, 20, z0 - 2.8, 44, 31, z0 - 1.8, "fire", glow=True), *[box(28 + 3.7 * k, 19, z0 - 3.4, 29.4 + 3.7 * k, 32, z0 - 2.6, "cast") for k in range(5)], *[drum("y", (x, 0, z0 - 2.4), 1.7, (8, 48), "copper", sides=10) for x in (70, 76, 82)], *[drum("z", (x, h, 0), 3, (z0 - 5.4, z0 - 4.4), "red", hollow=2, sides=12) for x, h in ((70, 22), (76, 29), (82, 36))],
        # flue and stack at the back
        box(MID - 14, 1.6, z1, MID + 14, 52, D - 2, "brick"), drum("y", (MID, 0, 132), 10, (52, 94), "brick", "soot", hollow=7, sides=20), *[drum("y", (MID, 0, 132), 11, (h, h + 3), "cast_rivet", hollow=9, sides=20) for h in (54, 72, 90)],
        # hoppers astride the roof and their loading deck
        *[box(MID - 13, 74, z - 9, MID + 13, 86, z + 9, "cast_rivet") for z in (52, 90)], *[box(MID - 7, 62, z - 5, MID + 7, 74, z + 5, "cast") for z in (52, 90)], *[box(MID - 11, 85, z - 7, MID + 11, 87, z + 7, "ore") for z in (52, 90)],
        box(x1 + 1, 66, 30, W - 1, 68, 112, "vent"), *[box(W - 2, 68, z, W - 1, 82, z + 1, "brass") for z in (30, 57, 84, 111)], box(W - 2, 81, 30, W - 1, 82, 112, "brass"), *[box(W - 5, 1.6, z, W - 2, 66, z + 3, "cast") for z in (32, 106)], *[box(W - 4, 4 + 6 * k, 20, W - 3, 5 + 6 * k, 30, "brass") for k in range(11)], *[box(W - 4, 1.6, z, W - 3, 68, z + 1, "brass") for z in (20, 29)],
        # air main with two blowers
        drum("z", (6, 56, 0), 4.5, (36, 126), "copper", "cast", sides=14), *[drum("x", (0, 56, z), 2.4, (6, x0 + 4), "copper", sides=10) for z in (50, 72, 94)], drum("x", (0, 14, 134), 11, (18, 34), "cast_rivet", sides=20), drum("y", (6, 0, 128), 3.4, (12, 56), "copper", sides=12), box(4, 10, 126, 20, 16, 134, "copper"),
        # launder out to a cross belt, moulds
        box(MID - 5, 16, 19, MID + 5, 18, z0 + 8, "brick"), *[box(MID + s, 18, 19, MID + s + 2, 21, z0 + 8, "brick") for s in (-5, 3)], box(6, 6, 17.6, W - 6, 9, 26, "cast", up="belt"), *[box(a, 1.6, 19, a + 3, 6, 25, "cast") for a in (10, 36, 74, 100)],
        *desk(48),
    ]
    stream = [group([box(MID - 3, 18, 21, MID + 3, 19.4, z0 + 9, "hot", glow=True), box(MID - 1.6, 9, 20.4, MID + 1.6, 18, 23, "fire", glow=True)], when=RUN)]
    flame = [pulse([box(x0 + 9, 20, z, x1 - 9, 26 + 4 * (k % 2), z + 8, "fire", glow=True)], (MID, 17, z + 4), 1.1, .18 * k, .3) for k, z in enumerate(range(44, 110, 12))]
    glow = [pulse([box(MID - 6, 10, z0 - .6, MID + 6, 16, z0 + .4, "hot", glow=True)], (MID, 13, z0), 1.4, 0, .15)]
    feed = [group([box(MID - 3, 68, z - 3, MID + 3, 73, z + 3, "ore")], slide((0, -1, 0), curve(2.4, [(0, 0), (.5, 6), (2.4, 6)], phase=p)), swell((MID, 70, z), curve(2.4, [(0, 1), (.5, .4), (.6, 0), (2, 0), (2.4, 1)], phase=p)), when=RUN) for z, p in ((52, 0), (90, 1.2))]
    blower = group([box(35, 13, 125, 36, 15, 143, "steel"), box(35, 5, 133, 36, 23, 135, "steel")], spin("x", (35, 14, 134), .7))
    smoke = puffs((MID, 90, 132), 5, 4, 2.6, 5, "smoke")
    return rig(SIZE, group(still), stream, flame, glow, feed, blower, smoke, _pigs(22, 9, 58, 106, 6, axis=0), sparks((MID, 10, 22), 1.5, .2, 12, count=8, life=.8, up=9), lamp(91, 58, 28))


def arc_battery():
    """Three carbon pillars dip into a steel pot, each in its turn, and the bath answers with light."""
    c = (MID, 0, 76)
    still = [
        box(0, 0, 0, W, 1.6, D, "gray"), box(0, 1.6, 13, W, 2, 14.4, "hazard"), box(8, 1.6, 34, 104, 8, 120, "graphite"),
        # pot, water panels, roof ring
        drum("y", c, 42, (8, 14), "cast_rivet", sides=32), drum("y", c, 40, (14, 46), "graphite", hollow=33, sides=32), *[drum("y", c, 42, (h, h + 3), "steel", hollow=39, sides=32) for h in (20, 30, 40)], drum("y", c, 33, (14, 26), "brick", sides=32), drum("y", c, 32.6, (26, 27), "hot", sides=32, glow=True), drum("y", c, 43, (46, 50), "red", hollow=28, sides=32), drum("y", c, 30, (48, 53), "ceramic", hollow=19, sides=32),
        *[box(c[0] + 38, 18, c[2] - 5, c[0] + 43, 40, c[2] + 5, "copper", turn=("y", 30 * k, c)) for k in range(12) if k not in (3, 9)],
        # three masts behind and the bus bars from the transformer room
        *[box(x - 4, 1.6, 122, x + 4, 94, 130, "white") for x in (24, 56, 88)], box(18, 88, 121, 94, 94, 131, "white"), box(17, 90, 120.4, 95, 91.4, 121.1, "cyan", glow=True), box(6, 1.6, 131, 106, 56, 143, "green_rivet"), *[box(12 + 8 * k, 12, 142.6, 17 + 8 * k, 44, 143.4, "vent") for k in range(12)], *[drum("y", (x, 0, 137), 3, (56, 66), "ceramic", sides=12) for x in (24, 56, 88)],
        # working platform down both sides
        *[box(a, 28, 34, a + 12, 30, 118, "vent") for a in (0, 100)], *[box(a, 1.6, z, a + 3, 28, z + 3, "gray") for a in (2, 107) for z in (36, 74, 112)], *[box(a, 30, z, a + 1, 44, z + 1, "hazard") for a in (.4, 110.6) for z in (34, 62, 90, 117)], *[box(a, 43, 34, a + 1, 44, 118, "hazard") for a in (.4, 110.6)],
        # spout to the front, mould wheel below
        box(MID - 6, 24, 22, MID + 6, 27, 42, "ceramic"), *[box(MID + s, 27, 22, MID + s + 2, 31, 42, "ceramic") for s in (-6, 4)], drum("y", (MID, 0, 25), 3, (1.6, 7), "cast", sides=12),
        *cabinet(4, 1.6, 17, 24, 30, 29), box(7, 14, 16.4, 21, 26, 17.1, "screen", glow=True), *cabinet(88, 1.6, 17, 108, 30, 29), *[box(91, 8 + 4 * k, 16.4, 105, 10 + 4 * k, 17.1, "vent") for k in range(4)],
        *desk(48),
    ]
    poles = []
    for k, (x, z) in enumerate(((MID - 11, 70), (MID + 11, 70), (MID, 88))):
        dip = slide((0, -1, 0), curve(4.5, [(0, 0), (.9, 14), (2.7, 14), (3.6, 0), (4.5, 0)], ease=True, phase=1.5 * k))
        mast = (24, 88, 56)[k]
        arm_z = 122
        arm = [box(min(x, mast) - 3, 82, z - 3, max(x, mast) + 3, 86, z + 3, "copper"), box(mast - 3, 82, z - 3, mast + 3, 86, arm_z + 2, "copper"), box(mast - 6, 78, 118, mast + 6, 90, 122, "red")]
        poles.append(group([drum("y", (x, 0, z), 5.4, (43, 92), "graphite", sides=16), *[drum("y", (x, 0, z), 5.7, (h, h + 1), "steel", sides=16) for h in (58, 72)], drum("y", (x, 0, z), 8, (78, 86), "brass", sides=16), *arm], dip))
        poles.append(group([drum("y", (x, 0, z), 5.6, (41, 44), "fire", sides=16, glow=True)], dip, when=RUN))
        for n in range(5):
            a = math.tau * n / 5
            bolt = box(x - .7, 26, z - .7, x + .7, 32, z + .7, "spark", turn=("z", 16 * (-1) ** n, (x, 28, z)), glow=True)
            start = 1 + .32 * n
            poles.append(group([bolt], shown((x, 28, z), 4.5, start, start + .16, phase=1.5 * k), slide((math.cos(a), 0, math.sin(a)), curve(4.5, [(0, 5), (4.5, 5)])), when=RUN))
    bath = [pulse([drum("y", c, 31, (26.4, 28), "fire", sides=32, glow=True)], (c[0], 27, c[2]), .9, 0, .08)]
    pour = group([box(MID - 3, 27, 22, MID + 3, 28.4, 42, "hot", glow=True), box(MID - 1.4, 8, 20.6, MID + 1.4, 27, 23, "fire", glow=True)], when=RUN)
    wheel = group([drum("y", (MID, 0, 25), 14, (5, 8), "cast", sides=24), *[box(MID - 3, 8, 13, MID + 3, 9, 19, "hot", turn=("y", 45 * k, (MID, 0, 25)), glow=True) for k in range(8)]], spin("y", (MID, 0, 25), 8))
    fume = [p for x in (MID - 24, MID + 24) for p in puffs((x, 54, 76), 24, 4, 2.4, 4.4, "smoke", (0, 6))]
    return rig(SIZE, group(still), poles, bath, pour, wheel, fume, sparks((MID, 30, 76), 1.5, .3, 24, count=12, life=.9, up=20), sparks((MID, 8, 22), 1.1, .1, 9, count=6, life=.6, up=6), lamp(98, 30, 23))


def plasma_pool():
    """Molten metal hangs in the air inside a cage of torches; ore spirals up into it, bars leave below."""
    c = (MID, 50, 80)
    ring = lambda y, r, t, tex, **k: drum("y", (MID, 0, 80), r, (y, y + t), tex, hollow=r - 4, sides=36, **k)
    still = [
        box(0, 0, 0, W, 1.6, D, "white"), box(0, 1.6, 13, W, 2, 14.2, "cyan", glow=True), drum("y", (MID, 0, 80), 50, (1.6, 6), "graphite", sides=36), ring(6, 50, 1.6, "cyan", glow=True), drum("y", (MID, 0, 80), 22, (6, 14), "white", sides=28), drum("y", (MID, 0, 80), 17, (14, 18), "copper", sides=28), drum("y", (MID, 0, 80), 10, (18, 20), "cyan", sides=24, glow=True),
        ring(88, 50, 6, "white"), drum("y", (MID, 0, 80), 22, (84, 94), "white", sides=28), drum("y", (MID, 0, 80), 17, (80, 84), "copper", sides=28), *[box(MID, 88, 77, MID + 48, 93, 83, "gray", turn=("y", 60 * k, (MID, 0, 80))) for k in range(6)],
    ]
    for k in range(6):
        turn = ("y", 60 * k, (MID, 0, 80))
        still += [box(MID + 43, 6, 75, MID + 51, 90, 85, "white", turn=turn), box(MID + 42.4, 14, 78.6, MID + 43.1, 82, 81.4, "cyan", turn=turn, glow=True), box(MID + 32, 45, 76, MID + 44, 55, 84, "graphite", turn=turn), box(MID + 27, 47.6, 77.6, MID + 32, 52.4, 82.4, "copper", turn=turn)]
    still += [
        *cabinet(3, 1.6, 17, 27, 42, 29), box(6, 24, 16.4, 24, 38, 17.1, "screen", glow=True), *cabinet(85, 1.6, 17, 109, 42, 29), box(88, 24, 16.4, 106, 38, 17.1, "screen", glow=True), box(30, 5, 18, 82, 8, 28, "graphite", up="belt"), *[box(30, 8, z, 82, 9.4, z + 1, "bright") for z in (17.4, 27.6)], *[box(a, 1.6, 20, a + 3, 5, 26, "gray") for a in (32, 77)],
        *[drum("y", (x, 0, 136), 7, (1.6, 62), "white", "gray", sides=18) for x in (16, 96)], *[drum("y", (x, 0, 136), 7.4, (h, h + 2), "violet", sides=18) for x in (16, 96) for h in (16, 34, 52)], *desk(48),
    ]
    blob = lambda r, tex, op: group([drum("y", (MID, 0, 80), r, (50 - r * .5, 50 + r * .5), tex, sides=16, glow=True), drum("y", (MID, 0, 80), r * .72, (50 - r * .86, 50 + r * .86), tex, sides=14, glow=True)], *op, when=RUN)
    melt = [blob(17, "hot", [swell(c, curve(2.4, [(0, .96), (1.2, 1.05), (2.4, .96)], ease=True)), spin("y", c, 5)]), blob(17.6, "ember", [swell(c, curve(1.7, [(0, .9), (.85, .98), (1.7, .9)], ease=True)), spin("y", c, -7)])]
    cold = group([drum("y", (MID, 0, 80), 9, (20, 27), "dull", sides=14)], when=["idle", "fault"])
    beams = [group([box(MID + 15, 49, 79, MID + 27, 51, 81, "cyan", turn=("y", 60 * k, (MID, 0, 80)), glow=True)], shown((MID, 50, 80), 1.2, .2 * k, min(1.2, .2 * k + .7)), when=RUN) for k in range(6)]
    halos = [group([drum("y", (MID, 0, 80), 27, (49.2, 50.8), "violet", hollow=25.6, sides=36, glow=True)], swing("x", c, curve(p, [(0, -a), (p / 2, a), (p, -a)], ease=True)), spin("y", c, p * 2), when=RUN) for p, a in ((3, 24), (4, -32))]
    ore = []
    for k in range(10):
        phase, base = 5 * k / 10, (MID + 34, 12, 80)
        lump = box(base[0] - 2, 10, 78, base[0] + 2, 14, 82, ("ore", "copper", "stone")[k % 3])
        ore.append(group([lump], swell(base, curve(5, [(0, 0), (.4, 1), (4.2, .8), (5, 0)], phase=phase)), slide((-1, 0, 0), curve(5, [(0, 0), (2.5, 6), (5, 24)], phase=phase)), slide((0, 1, 0), curve(5, [(0, 0), (5, 38)], phase=phase)), spin("y", (MID, 0, 80), 2.5, phase=36 * k), when=RUN))
    return rig(SIZE, group(still), melt, cold, beams, halos, ore, _pigs(23, 8, 31, 81, 5, axis=0), lamp(97, 42, 23))


RIGS = {f.__name__: f for f in (hearth_hall, arc_battery, plasma_pool)}
BLOCKS = {"bulk_furnace_t1_whole": "hearth_hall", "bulk_furnace_t2_whole": "arc_battery", "bulk_furnace_t3_whole": "plasma_pool"}
CELLS = None
