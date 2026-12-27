"""The airship side of the aircraft plant: the long table where envelopes are sewn and coated, and the mooring frame
where a gondola is hung under its gas bag. One block is about a metre; the airship is drawn at half size."""
from pack_rig_kit import box, curve, drum, group, puffs, rig, slide
from pack_rigs_chip import RUN, console

STILL = ["idle", "fault"]
# The gas bag from bow to stern: start, end, radius.
BAG = ((0, 10, 16), (10, 26, 30), (26, 50, 40), (50, 120, 44), (120, 146, 38), (146, 166, 27), (166, 180, 14))


def gasbag():
    """Cloth runs off a roll, under a sewing gantry and a coating roller. 6 x 3 x 3."""
    solids = [box(6, 4, 8, 90, 16, 40, "gray"), box(8, 16, 10, 88, 17, 38, "white"), drum("z", (12, 24, 0), 7, (10, 38), "white", "steel", sides=14),
              drum("z", (82, 22, 0), 5, (10, 38), "red", "steel", sides=14), *[box(58, 4, z, 62, 40, z + 3, "steel_rivet") for z in (5, 40)], box(57, 36, 5, 63, 42, 43, "lamp_amber"), *console(34, 26, 42)]
    head = [box(56, 22, 12, 64, 37, 20, "lamp_amber"), box(59.4, 17, 15.4, 60.6, 22, 16.6, "bright")]
    path = slide((0, 0, 1), curve(6, [(0, 0), (3, 16), (6, 0)]))
    return rig((6, 3, 3), group(solids), group(head, path, when=RUN), group(head, when=STILL))


def mooring():
    """A gas bag held between four masts while the gondola is winched up under it. 9 x 9 x 13."""
    w, h, d = 144, 144, 208
    x, y, z = 72, 88, 14
    masts = [box(a, 2, b, a + 6, 132, b + 6, "lamp_amber") for a in (6, w - 12) for b in (40, 150)]
    solids = [box(0, 0, 0, w, 2, d, "gray"), *[box(0, 2, a, w, 2.3, a + 3, "hazard") for a in (4, d - 7)], *masts,
              *[box(6, 132, b, w - 6, 138, b + 6, "lamp_amber") for b in (40, 150)], *[box(a, 126, 46, a + 6, 132, 150, "steel") for a in (6, w - 12)],
              *console(20, 24, 24)]
    bag = [drum("z", (x, y, 0), r, (z + a, z + b), "red" if n in (0, len(BAG) - 1) else "white", sides=20) for n, (a, b, r) in enumerate(BAG)]
    fins = [box(x - 1.5, y + 14, z + 150, x + 1.5, y + 44, z + 184, "red"), *[box(min(x + f * 14, x + f * 48), y - 1.5, z + 150, max(x + f * 14, x + f * 48), y + 1.5, z + 184, "red") for f in (-1, 1)]]
    gondola = [box(x - 14, 12, 74, x + 14, 26, 134, "white"), box(x - 14, 26, 74, x + 14, 34, 96, "cyan"), box(x - 12, 8, 78, x + 12, 12, 130, "steel"),
               *[box(x + f * 18 - 3, 16, 122, x + f * 18 + 3, 22, 136, "gray") for f in (-1, 1)]]
    ropes = [box(x + a, 34, b, x + a + 1, 46, b + 1, "graphite") for a in (-13, 12) for b in (76, 131)]
    lift = slide((0, 1, 0), curve(24, [(0, -6), (10, 4), (18, 4), (24, -6)], ease=True))
    vent = puffs((x, 40, 104), 8, 3, 1.4, 2, "puff", (0, 10))
    return rig((9, 9, 13), group(solids + bag + fins), group(gondola + ropes, lift, when=RUN), group(gondola + ropes, when=STILL), vent)


RIGS = {"air_gasbag": gasbag, "air_mooring": mooring}
BLOCKS = {f"{k}_t4": k for k in RIGS}
CELLS = "shape"
