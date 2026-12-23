"""Real shapes of the utility blocks: lift pad, bounce pad and the wet sponge.

Mirrors `mw_mod_blocks::utility`. The pads are thin slabs on the cell floor (the player stands on the
top, so the cell above is free); the desk bell keeps the shape from the furniture table.
Boxes are in 1/16 units, multiples of 0.5.
"""

METAL, GLASS, WOOD = "metal_block", "lamp_white", "planks"


def box(lo, hi, tex):
    return {"from": lo, "to": hi, "faces": {"all": tex}}


def entry(boxes, tex, render="cutout"):
    # The shells are factory placeholders and the `blocks` pack ships with the factory group.
    return {"feature": "factory", "model": "faces", "render": render, "faces": {"all": tex}, "parts": {"boxes": boxes}}


def _anvil():
    """Four-box anvil mirroring `walk_shapes.txt`, reusing existing iron textures."""
    side = {"all": "iron_block"}
    top = {"down": "iron_block", "side": "iron_block", "up": "plate"}
    boxes = [
        {"from": [2, 0, 4], "to": [14, 4, 12], "faces": side},
        {"from": [5, 4, 6], "to": [11, 10, 10], "faces": side},
        {"from": [1, 10, 4], "to": [13, 15, 12], "faces": top},
        {"from": [13, 11, 5], "to": [16, 14, 11], "faces": top},
    ]
    faces = {"down": "iron_block", "front": "iron_block", "side": "iron_block", "up": "plate"}
    return {"feature": "factory", "model": "faces", "faces": faces, "parts": {"boxes": boxes}}


def utility_blocks():
    """Entries without the base: prefix."""
    return {
        "anvil": _anvil(),
        "lift_pad": entry([box([1, 0, 1], [15, 3, 15], METAL), box([4, 3, 4], [12, 4, 12], GLASS)], METAL),
        "wet_sponge": {"model": "faces", "faces": {"all": "wet_sponge"}},
        "bounce_pad": entry([box([0, 0, 0], [16, 4, 16], WOOD), box([2, 4, 2], [14, 5, 14], METAL)], WOOD),
    }
