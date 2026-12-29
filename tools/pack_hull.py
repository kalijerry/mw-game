"""Steel plate blocks of ship hulls (riveted or welded, iron or steel) and the two tools that mend them.

Seams run along the block's axis on every face that shows them, so the laying direction is visible. Placeholder art; the final look is the art owner's.
"""
from pack_canvas import Canvas
from pack_hand_tools import hammer
from pack_palette import RAMPS

METALS = (("iron", "steel"), ("steel", "slate"))
JOINTS = ("riveted", "welded")


def _face(size, ramp, joint, flat=False):
    """Seams run up the tile, or across it when `flat`."""
    c = Canvas(size)

    def rect(x0, y0, x1, y1, color):
        c.rect(*((y0, x0, y1, x1) if flat else (x0, y0, x1, y1)), color)

    def dot(x, y, color):
        c.pixel(*((y, x) if flat else (x, y)), color)

    c.rect(0, 0, 16, 16, ramp[2])
    for x in (0, 8):  # one seam every half block, along the laying direction
        if joint == "riveted":
            rect(x, 0, x + 1, 16, ramp[0])
            rect(x + 1, 0, x + 4, 16, ramp[3])  # the overlapping strake
            for y in (1, 5, 9, 13):
                dot(x + 2, y, ramp[4])
                dot(x + 2, y + 1, ramp[0])
        else:
            for y in range(16):  # a continuous bead
                dot(x, y, ramp[3 if y % 3 else 4])
                dot(x + 1, y, ramp[1 if y % 3 else 3])
    return c.image()


def _end(size, ramp):
    c = Canvas(size)
    c.rect(0, 0, 16, 16, ramp[1])
    c.rect(1, 1, 15, 15, ramp[2])
    c.rect(1, 7, 15, 9, ramp[1])
    return c.image()


def _torch():
    c = Canvas(16)
    brass, steel, flame = RAMPS["copper"], RAMPS["steel"], RAMPS["amber"]
    for i in range(8):  # handle and pipe
        c.rect(2 + i, 12 - i, 4 + i, 14 - i, brass[1 if i < 4 else 2])
    c.rect(9, 3, 13, 7, steel[2])
    c.rect(10, 4, 12, 6, steel[4])
    c.rect(12, 1, 15, 4, flame[2])
    c.pixel(13, 2, flame[4])
    return c.image()


def hull_tiles(size=16):
    out = {}
    for metal, ramp in METALS:
        out[f"hull_{metal}_end"] = _end(size, RAMPS[ramp])
        for joint in JOINTS:
            out[f"hull_{metal}_{joint}"] = _face(size, RAMPS[ramp], joint)
            out[f"hull_{metal}_{joint}_flat"] = _face(size, RAMPS[ramp], joint, flat=True)
    return out


def hull_blocks():
    """Entries without the base: prefix.

    The `:x` and `:z` states move textures between faces without turning them, so each one names
    its faces: the ends sit on the axis, and the seams run along it everywhere else.
    """
    out = {}
    for metal, _ in METALS:
        end = f"hull_{metal}_end"
        for joint in JOINTS:
            up, flat = f"hull_{metal}_{joint}", f"hull_{metal}_{joint}_flat"
            name = f"{metal}_hull_{joint}"
            for label, faces in (
                ("", {"down": end, "up": end, "side": up}),
                (":x", {"east": end, "west": end, "side": flat, "up": flat, "down": flat}),
                (":z", {"north": end, "south": end, "side": flat, "up": up, "down": up}),
            ):
                out[name + label] = {"model": "faces", "faces": faces}
    return out


def hull_icons():
    return {"hull_hammer": hammer("steel"), "welding_torch": _torch()}
