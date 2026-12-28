"""The whole-plate look of formed multi-block casings.

Casing plates join with their neighbours into one framed wall; kiln bricks are a seamless running
bond. The style rules are in docs/guides/art-style.md. Output is deterministic.
"""
from pack_canvas import Canvas
from pack_palette import RAMPS, mixed, ramp

# muted bronze, light enough to read on a whole wall under indoor lamps
BRONZE = ramp("#52473e", "#766555", "#917d69", "#a99581", "#c4b29e")
BRONZE_BAND = mixed(BRONZE[2], BRONZE[3], 0.5)


def plate(size):
    """Bronze casing with one riveted band. Plates join into a sheet (`"joins": "sheet"`), so only the
    outermost ring is frame and rows and columns 1..14 run on into the next block."""
    c = Canvas(size)
    c.rect(0, 0, 16, 16, BRONZE[0])  # frame
    c.rect(1, 1, 15, 15, BRONZE[2])
    c.rect(0, 6, 16, 7, BRONZE[3])  # the band reaches the edge; the frame is cut where plates join
    c.rect(0, 7, 16, 9, BRONZE_BAND)
    c.rect(0, 9, 16, 10, BRONZE[1])
    for x, y, tone in ((7, 7, 4), (8, 7, 3), (7, 8, 3), (8, 8, 0)):
        c.pixel(x, y, BRONZE[tone])
    for x in (0, 15):
        c.rect(x, 0, x + 1, 16, BRONZE[0])
    return c


def brick_plate(size):
    """Seamless running-bond bricks for tiled plates: courses of 4 grid units, vertical joints every 8 and
    shifted by 4 on odd courses, so it repeats cleanly at every block edge of a merged plate."""
    soil = RAMPS["soil"]
    c = Canvas(size)
    c.rect(0, 0, 16, 16, soil[0])  # mortar
    for row in range(4):
        y = row * 4
        for k in range(2):
            joint = (k * 8 + (4 if row % 2 else 0)) % 16
            tone = soil[2] if (row + k) % 2 == 0 else soil[1]
            lo, hi = joint + 1, joint + 8  # the brick, one unit of mortar after the joint
            for x0, x1 in ((lo, min(hi, 16)), (0, hi - 16)):  # a brick may wrap past the right edge
                if x1 > x0:
                    c.rect(x0, y + 1, x1, y + 4, tone)
                    c.rect(x0, y + 1, x1, y + 2, soil[3])
    return c


def plate_tiles(size=16):
    return {"plant_plate": plate(size).image(), "plant_plate_brick": brick_plate(size).image()}


def plate_entry():
    """blocks.json entry of `base:plate_casing`: the same tile on every face."""
    return {"model": "faces", "faces": {"all": "plant_plate"}, "joins": "sheet"}


def plate_brick_entry():
    """blocks.json entry of `base:plate_brick`."""
    return {"model": "faces", "faces": {"all": "plant_plate_brick"}}
