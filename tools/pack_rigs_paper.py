"""Machines of the paper mill, one block to the metre: chipper, grinder, digester, washer and bleach towers, stock
preparation, black liquor recovery, the in-line paper machine and the printing press."""

from pack_rig_kit import box, curve, drum, group, lamp, puffs, rig, slide, spin

RUN = ["run"]


def rolls(spots, z0, z1, tex, speed=1.0):
    """Cross-machine rolls at (x, y, radius), turning while the machine runs."""
    solids = [drum("z", (x, y, 0), r, (z0, z1), tex, "steel", sides=12) for x, y, r in spots]
    marks = [group([box(x - 0.6, y - r, z0 - 0.3, x + 0.6, y + r, z0, "graphite")], spin("z", (x, y, z0), speed), when=RUN) for x, y, r in spots]
    return [group(solids), *marks]


def frame(w, h, d, tex="steel"):
    """A bed and two side rails."""
    posts = [box(x, 0, z, x + 3, h, z + 3, tex) for x in (1, w - 4) for z in (1, d - 4)]
    return posts + [box(0, h, 0, w, h + 2, 3, "gray"), box(0, h, d - 3, w, h + 2, d, "gray")]


def chipper():
    """A hooded disc with an infeed chute. 3 x 2 x 2."""
    body = [box(0, 0, 0, 48, 8, 32, "gray"), box(14, 8, 4, 34, 28, 28, "lamp_amber"), box(34, 8, 8, 48, 14, 24, "steel")]
    disc = [drum("x", (0, 18, 16), 9, (11, 14), "steel", "graphite", sides=14)]
    return rig((3, 2, 2), group(body), group(disc, spin("x", (12, 18, 16), 2), when=RUN), group(disc, when=["idle", "fault"]))


def grinder():
    """A stone drum in a trough, logs pressed down on it. 3 x 2 x 2."""
    body = [box(0, 0, 0, 48, 10, 32, "gray"), box(4, 10, 2, 44, 12, 30, "cyan"), box(16, 24, 4, 32, 32, 28, "graphite")]
    return rig((3, 2, 2), group(body), rolls([(24, 17, 8)], 4, 28, "white", 1.2))


def digester():
    """A tall pressure cooker with a steam line and a blow pipe. 3 x 5 x 3."""
    body = [box(0, 0, 0, 48, 4, 48, "gray"), drum("y", (24, 0, 24), 18, (12, 68), "steel", "white", sides=18),
            drum("y", (24, 0, 24), 9, (4, 12), "graphite", sides=12), drum("y", (24, 0, 24), 9, (68, 76), "graphite", sides=12),
            drum("y", (45, 0, 24), 2, (0, 70), "copper", sides=8), box(18, 34, 4, 30, 44, 7, "graphite")]
    on = group([box(21, 37, 3.4, 27, 41, 4, "lamp_amber", glow=True)], when=RUN)
    return rig((3, 5, 3), group(body), on, puffs((24, 76, 24), 2, 2, 2, 3, "puff", (1, 1)))


def washer():
    """Two suction drums over a vat. 3 x 2 x 2."""
    body = [box(0, 0, 0, 48, 10, 32, "white"), box(3, 10, 3, 45, 11, 29, "cyan")]
    return rig((3, 2, 2), group(body), rolls([(14, 16, 7), (34, 16, 7)], 3, 29, "steel", 0.6))


def bleach_tower(band):
    body = [box(0, 0, 0, 32, 4, 32, "gray"), drum("y", (16, 0, 16), 13, (4, 56), "white", "steel", sides=16),
            drum("y", (16, 0, 16), 14, (38, 42), band, sides=16), drum("y", (30, 0, 16), 1.6, (0, 58), "steel", sides=8),
            box(10, 56, 10, 22, 62, 22, "graphite")]
    on = group([box(13, 20, 2, 19, 30, 3.4, band, glow=True)], when=RUN)
    return rig((2, 4, 2), group(body), on, lamp(13, 62, 2))


def bleach_chlorine():
    """A lined tower with a yellow-green band. 2 x 4 x 2."""
    return bleach_tower("lamp_amber")


def bleach_oxygen():
    """A pressure tower with a blue band. 2 x 4 x 2."""
    return bleach_tower("cyan")


def beater(tex, speed):
    body = [box(0, 0, 0, 48, 10, 32, "gray"), box(2, 10, 2, 46, 16, 6, "steel"), box(2, 10, 26, 46, 16, 30, "steel"),
            box(3, 10, 6, 45, 11, 26, "cyan"), box(36, 16, 10, 46, 24, 22, "graphite")]
    return rig((3, 2, 2), group(body), rolls([(20, 18, 7)], 6, 26, tex, speed))


def filter_beater():
    """A lightly set bar roll in an oval vat, with a mould tray beside it. 3 x 2 x 2."""
    return beater("white", 0.8)


def fine_beater():
    """A heavy bar roll run close to its bedplate. 3 x 2 x 2."""
    return beater("copper", 2.0)


def blender():
    """A round chest with a slow agitator. 3 x 2 x 3."""
    body = [drum("y", (24, 0, 24), 22, (0, 24), "gray", "steel", hollow=19, sides=18), box(6, 2, 6, 42, 16, 42, "cyan"),
            box(2, 26, 22, 46, 29, 26, "steel")]
    arm = [box(10, 17, 23, 38, 19, 25, "bright"), box(23, 17, 23, 25, 26, 25, "graphite")]
    return rig((3, 2, 3), group(body), group(arm, spin("y", (24, 18, 24), 0.5), when=RUN), group(arm, when=["idle", "fault"]))


def evaporator():
    """Two slim effect bodies joined by a vapour duct. 2 x 4 x 2."""
    body = [box(0, 0, 0, 32, 4, 32, "gray"), drum("y", (9, 0, 16), 7, (4, 50), "steel", "white", sides=12),
            drum("y", (23, 0, 16), 7, (4, 42), "steel", "white", sides=12), box(8, 50, 14, 24, 56, 18, "graphite"),
            box(21, 42, 14, 25, 56, 18, "graphite")]
    on = group([box(6, 22, 8, 12, 28, 9, "lamp_amber", glow=True), box(20, 18, 8, 26, 24, 9, "lamp_amber", glow=True)], when=RUN)
    return rig((2, 4, 2), group(body), on, puffs((9, 52, 16), 1, 2, 2, 3, "puff", (1, 1)))


def recovery_boiler():
    """A clad furnace shaft with a smelt spout and a stack. 4 x 5 x 4."""
    body = [box(0, 0, 0, 64, 6, 64, "gray"), box(8, 6, 8, 48, 62, 48, "steel_rivet"), box(8, 62, 8, 48, 66, 48, "steel"),
            drum("y", (56, 0, 54), 6, (6, 78), "white", "graphite", sides=12), box(48, 50, 30, 56, 56, 54, "graphite"),
            box(22, 6, 2, 34, 9, 8, "copper")]
    fire = group([box(16, 14, 7, 40, 26, 8, "hot", glow=True), box(25, 9, 3, 31, 10, 8, "hot", glow=True)], when=RUN)
    return rig((4, 5, 4), group(body), fire, puffs((56, 78, 54), 3, 3, 3, 4, "puff", (1, 1)), lamp(10, 66, 10))


def causticizer():
    """A wide slaking tank with a rake. 3 x 2 x 3."""
    body = [drum("y", (24, 0, 24), 23, (0, 16), "white", "steel", hollow=20, sides=18), box(6, 2, 6, 42, 12, 42, "steel_rivet"),
            box(0, 20, 22, 48, 23, 26, "graphite")]
    rake = [box(8, 13, 23, 40, 14, 25, "bright"), box(23, 13, 23, 25, 20, 25, "steel")]
    return rig((3, 2, 3), group(body), group(rake, spin("y", (24, 14, 24), 0.3), when=RUN), group(rake, when=["idle", "fault"]))


def lime_kiln():
    """A long turning tube on two tyres with a burner hood. 5 x 3 x 2."""
    body = [box(8, 0, 4, 16, 12, 28, "gray"), box(56, 0, 4, 64, 12, 28, "gray"), box(70, 0, 4, 80, 30, 28, "graphite")]
    tube = [drum("x", (0, 24, 16), 11, (2, 70), "lamp_amber", "steel", sides=16)]
    tyres = [drum("x", (0, 24, 16), 13, (x, x + 4), "steel", "graphite", sides=16) for x in (10, 58)]
    ribs = [box(x, 34.6, 14, x + 2, 36, 18, "graphite") for x in range(20, 56, 8)]
    flame = group([box(79, 18, 10, 80, 28, 22, "hot", glow=True)], when=RUN)
    return rig((5, 3, 2), group(body + tube + tyres), group(ribs, spin("x", (40, 24, 16), 0.4), when=RUN),
               group(ribs, when=["idle", "fault"]), flame)


def former():
    """The headbox pours onto a long wire running over table rolls. 4 x 2 x 2."""
    body = frame(64, 12, 32) + [box(0, 12, 3, 12, 30, 29, "steel"), box(12, 18, 3, 64, 19, 29, "green_rivet")]
    return rig((4, 2, 2), group(body), rolls([(x, 14, 3) for x in (16, 30, 44, 58)], 3, 29, "bright", 1.5), lamp(4, 30, 8))


def press():
    """Stacked press rolls squeezing the web. 3 x 3 x 2."""
    body = frame(48, 10, 32) + [box(x, 12, z, x + 4, 44, z + 3, "steel") for x in (8, 36) for z in (0, 29)]
    body += [box(6, 40, 0, 42, 44, 32, "graphite")]
    return rig((3, 3, 2), group(body), rolls([(24, 18, 7), (24, 32, 7)], 3, 29, "steel", 0.8))


def dryer(hood, speed, cans):
    body = frame(64, 8, 32) + [box(0, 40, 2, 64, 46, 30, hood), box(2, 30, 0, 6, 40, 3, "steel"), box(58, 30, 0, 62, 40, 3, "steel")]
    spots = [(8 + i * (48 // (cans - 1)), 18 + 8 * (i % 2), 7) for i in range(cans)]
    return rig((4, 3, 2), group(body), rolls(spots, 3, 29, "white", speed), puffs((32, 46, 16), 3, 2, 2, 3, "puff", (1, 1)))


def fast_dryer():
    """A closed hood over five small cylinders. 4 x 3 x 2."""
    return dryer("lamp_amber", 2.0, 5)


def slow_dryer():
    """An open hood over four cylinders turning slowly. 4 x 3 x 2."""
    return dryer("white", 0.5, 4)


def sheet_mould():
    """A round mould in a vat with a felt take-off. 3 x 2 x 2."""
    body = [box(0, 0, 0, 28, 14, 32, "white"), box(3, 14, 3, 25, 15, 29, "cyan"), box(28, 10, 4, 48, 12, 28, "gray"),
            box(30, 0, 6, 33, 10, 9, "steel"), box(43, 0, 23, 46, 10, 26, "steel")]
    return rig((3, 2, 2), group(body), rolls([(14, 18, 9), (38, 16, 4)], 4, 28, "steel_rivet", 0.7))


def board_machine():
    """Several vats in a row laminating plies into board. 5 x 3 x 2."""
    body = frame(80, 10, 32) + [box(x, 0, 4, x + 14, 14, 28, "gray") for x in (6, 30, 54)] + [box(4, 34, 2, 76, 38, 30, "steel_rivet")]
    body += [box(x, 12, z, x + 3, 34, z + 2, "steel") for x in (2, 75) for z in (0, 30)]
    spots = [(x, 19, 6) for x in (13, 37, 61)] + [(x, 27, 4) for x in (25, 49, 72)]
    return rig((5, 3, 2), group(body), rolls(spots, 4, 28, "steel", 0.9), lamp(74, 38, 6))


def saveall():
    """A small disc filter catching fibre out of the white water. 2 x 2 x 2."""
    body = [box(0, 0, 0, 32, 12, 32, "white"), box(3, 12, 3, 29, 13, 29, "cyan")]
    discs = [drum("x", (0, 18, 16), 9, (x, x + 2), "steel_rivet", "steel", sides=14) for x in (8, 15, 22)]
    return rig((2, 2, 2), group(body), group(discs, spin("x", (16, 18, 16), 0.6), when=RUN), group(discs, when=["idle", "fault"]))


def printer():
    """Ink rollers over a flat bed that shuttles sheets through. 3 x 2 x 2."""
    body = frame(48, 10, 32) + [box(0, 12, 3, 48, 13, 29, "graphite"), box(16, 24, 0, 32, 28, 32, "steel")]
    sheet = [box(6, 13, 6, 20, 13.6, 26, "white")]
    run = slide((1, 0, 0), curve(3, [(0, 0), (1.5, 22), (3, 0)], ease=True))
    return rig((3, 2, 2), group(body), rolls([(24, 19, 5)], 4, 28, "cyan", 1.2), group(sheet, run, when=RUN),
               group(sheet, when=["idle", "fault"]))


RIGS = {"paper_chipper": chipper, "paper_grinder": grinder, "paper_digester": digester, "paper_washer": washer,
        "paper_bleach_chlorine": bleach_chlorine, "paper_bleach_oxygen": bleach_oxygen, "paper_beater_free": filter_beater,
        "paper_beater_fine": fine_beater, "paper_blender": blender, "paper_evaporator": evaporator,
        "paper_recovery_boiler": recovery_boiler, "paper_causticizer": causticizer, "paper_lime_kiln": lime_kiln,
        "paper_former": former, "paper_press": press, "paper_dryer_fast": fast_dryer, "paper_dryer_slow": slow_dryer,
        "paper_sheet_mould": sheet_mould, "paper_board_machine": board_machine, "paper_saveall": saveall, "paper_printer": printer}
BLOCKS = {f"{k}_t5": k for k in RIGS}
CELLS = "shape"
