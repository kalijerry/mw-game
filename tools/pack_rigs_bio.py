"""Stations of the bio plant, one block to the metre: the sterilising vessel, seed tank, continuous fermenter,
disc centrifuge, chromatography columns, scaffold seeding bench, perfusion rack, tissue inspector and electrode
bonder. The neural and predictive racks and the vision tester reuse the data centre and board-works skeletons."""

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin

RUN = ["run"]


def legs(w, d, h):
    return [box(x, 0, z, x + 3, h, z + 3, "steel") for x in (1, w - 4) for z in (1, d - 4)]


def sterilizer():
    """A jacketed pressure vessel on legs with a steam line up the side. 2 x 3 x 2."""
    body = legs(32, 32, 8) + [drum("y", (16, 0, 16), 13, (8, 42), "white", "steel", sides=16),
                              drum("y", (16, 0, 16), 6, (42, 48), "steel", sides=10),
                              drum("y", (30, 0, 16), 1.6, (0, 44), "copper", sides=8), box(10, 22, 1, 22, 30, 4, "graphite")]
    on = group([box(13, 24, 0.4, 19, 28, 1, "lamp_amber", glow=True)], when=RUN)
    return rig((2, 3, 2), group(body), on, puffs((16, 46, 16), 2, 2, 2, 3, "puff", (1, 1)))


def seed_tank():
    """A small stirred tank with a sight glass. 2 x 2 x 2."""
    body = legs(32, 32, 6) + [drum("y", (16, 0, 16), 12, (6, 26), "steel", "white", sides=14),
                              box(13, 10, 2, 19, 22, 5, "cyan"), box(12, 26, 12, 20, 32, 20, "graphite")]
    blade = [box(6, 32 - 3, 15, 26, 32 - 2, 17, "bright")]
    return rig((2, 2, 2), group(body), group(blade, spin("y", (16, 30, 16), 1.5), when=RUN), group(blade, when=["idle", "fault"]))


def fermenter():
    """A tall tank with a top drive, air ring and a ladder-side feed line. 3 x 4 x 3."""
    body = [box(0, 0, 0, 48, 4, 48, "gray"), drum("y", (24, 0, 24), 20, (4, 52), "steel", "white", sides=18),
            drum("y", (24, 0, 24), 22, (14, 17), "cyan", sides=18), drum("y", (24, 0, 24), 9, (52, 60), "graphite", sides=12),
            box(19, 60, 19, 29, 64, 29, "lamp_amber"), drum("y", (45, 0, 24), 2, (0, 50), "copper", sides=8)]
    eyes = group([box(21, y, 2.4, 27, y + 5, 4.4, "cyan", glow=True) for y in (24, 36)], when=RUN)
    return rig((3, 4, 3), group(body), eyes, lamp(20, 61, 3))


def centrifuge():
    """A squat housing with a spinning bowl cap. 2 x 2 x 2."""
    body = [box(0, 0, 0, 32, 6, 32, "gray"), drum("y", (16, 0, 16), 14, (6, 22), "white", "steel", sides=16),
            drum("y", (16, 0, 16), 7, (22, 28), "steel", sides=12), box(28, 6, 12, 32, 18, 20, "copper")]
    cap = [box(8, 28, 14, 24, 32, 18, "graphite"), box(14, 28, 8, 18, 31, 24, "bright")]
    return rig((2, 2, 2), group(body), group(cap, spin("y", (16, 30, 16), 4), when=RUN), group(cap, when=["idle", "fault"]))


def chromatograph():
    """Three packed glass columns in a frame with a manifold below. 3 x 3 x 1."""
    frame = [box(0, 0, 0, 48, 8, 16, "graphite"), box(0, 44, 2, 48, 48, 14, "steel"),
             box(0, 8, 6, 2, 44, 10, "steel"), box(46, 8, 6, 48, 44, 10, "steel")]
    columns = [drum("y", (x, 0, 8), 5, (10, 42), "cyan", "steel", sides=12) for x in (12, 24, 36)]
    on = group([box(x - 2, 3, 0, x + 2, 6, 0.6, "lamp_amber", glow=True) for x in (12, 24, 36)], when=RUN)
    return rig((3, 3, 1), group(frame + columns), on)


def seeder():
    """A closed glove bench: glass hood over a tray table. 3 x 2 x 2."""
    body = legs(48, 32, 13) + [box(0, 13, 0, 48, 15, 32, "white"), box(0, 15, 29, 48, 32, 32, "white"),
                               box(0, 15, 0, 2, 32, 29, "cyan"), box(46, 15, 0, 48, 32, 29, "cyan"),
                               box(0, 30, 0, 48, 32, 29, "steel"), box(8, 15, 8, 40, 17, 24, "steel_rivet")]
    head = [box(12, 22, 14, 16, 30, 18, "bright"), box(13, 19, 15, 15, 22, 17, "lamp_amber")]
    run = slide((1, 0, 0), curve(8, [(0, 0), (3, 20), (5, 20), (8, 0)], ease=True))
    return rig((3, 2, 2), group(body), group(head, run, when=RUN), group(head, when=["idle", "fault"]))


def perfusion():
    """Shelves of culture trays with a feed riser and a drain riser. 3 x 3 x 2."""
    body = [box(0, 0, 0, 48, 4, 32, "gray"), box(0, 44, 0, 48, 48, 32, "steel")]
    body += [box(x, 4, z, x + 3, 44, z + 3, "steel") for x in (0, 45) for z in (0, 29)]
    body += [box(3, y, 2, 45, y + 3, 30, "white") for y in (10, 22, 34)]
    body += [drum("y", (x, 0, 30), 1.5, (4, 44), tex, sides=8) for x, tex in ((6, "cyan"), (42, "copper"))]
    on = group([box(x, y + 3, 8, x + 8, y + 5, 24, "lamp_amber", glow=True) for x in (8, 20, 32) for y in (10, 22, 34)], when=RUN)
    return rig((3, 3, 2), group(body), on)


def inspector():
    """A hooded microscope stage with a screen. 2 x 2 x 2."""
    body = legs(32, 32, 12) + [box(0, 12, 0, 32, 15, 32, "white"), box(12, 15, 20, 20, 32, 30, "graphite"),
                               box(12, 24, 10, 20, 30, 20, "graphite"), box(9, 15, 8, 23, 17, 20, "steel_rivet"),
                               box(22, 18, 24, 32, 30, 27, "screen", glow=True)]
    beam = group([box(14, 17, 12, 18, 24, 16, "cyan", glow=True)], when=RUN)
    return rig((2, 2, 2), group(body), beam)


def bonder():
    """A granite stage with a gantry carrying the placing head. 3 x 2 x 2."""
    body = [box(0, 0, 0, 48, 14, 32, "gray"), box(6, 14, 6, 42, 16, 26, "graphite"),
            box(0, 14, 28, 4, 32, 32, "steel"), box(44, 14, 28, 48, 32, 32, "steel"), box(0, 28, 26, 48, 32, 32, "steel")]
    head = [box(10, 20, 22, 16, 30, 28, "lamp_amber"), box(12, 17, 14, 14, 24, 24, "bright")]
    run = slide((1, 0, 0), curve(8, [(0, 0), (2, 22), (6, 22), (8, 0)], ease=True))
    return rig((3, 2, 2), group(body), group(head, run, when=RUN), group(head, when=["idle", "fault"]))


RIGS = {"bio_sterilizer": sterilizer, "bio_seed_tank": seed_tank, "bio_fermenter": fermenter,
        "bio_centrifuge": centrifuge, "bio_chromatograph": chromatograph, "bio_seeder": seeder,
        "bio_perfusion": perfusion, "bio_inspector": inspector, "bio_bonder": bonder}
BLOCKS = {k: k for k in RIGS}
CELLS = "shape"
