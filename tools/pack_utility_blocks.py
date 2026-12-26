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
    return {"model": "faces", "faces": faces, "parts": {"boxes": boxes}}


def _blast_furnace():
    """Armored high-speed ore furnace reusing iron, plate, furnace, and fire textures."""
    iron, stone = "iron_block", "furnace_side"
    boxes = [
        box([0, 0, 0], [16, 4, 16], iron),
        box([1, 4, 1], [4, 10, 15], stone),
        box([12, 4, 1], [15, 10, 15], stone),
        {"from": [4, 4, 6], "to": [12, 10, 15], "faces": {"all": stone, "front": "furnace_fire"}},
        box([0, 10, 0], [16, 14, 16], iron),
        {"from": [2, 14, 2], "to": [14, 16, 14], "faces": {"all": iron, "up": "soot"}},
        {"from": [4.5, 4, 4.5], "to": [7.5, 7.5, 5.5], "faces": {"all": "torch_flame"}, "flame": True},
        {"from": [8, 4, 4.5], "to": [11, 7, 5.5], "faces": {"all": "torch_flame"}, "flame": True},
        box([5.5, 4, 2], [6.5, 9, 3], "iron_bar"),
        box([9.5, 4, 2], [10.5, 9, 3], "iron_bar"),
    ]
    faces = {"front": "furnace_front", "side": iron, "up": "plate", "down": stone}
    return {"model": "faces", "faces": faces, "parts": {"boxes": boxes}}


def _smoker():
    """Timber-framed fast food smoker reusing log, planks, furnace, soot, and fire textures."""
    stone, wood = "furnace_side", "log_side"
    boxes = [
        box([0, 0, 0], [16, 3, 16], wood),
        box([1, 3, 1], [4, 9, 15], stone),
        box([12, 3, 1], [15, 9, 15], stone),
        {"from": [4, 3, 6], "to": [12, 9, 15], "faces": {"all": stone, "front": "furnace_fire"}},
        box([0, 9, 0], [16, 13, 16], wood),
        {"from": [3, 13, 3], "to": [13, 16, 13], "faces": {"all": "planks", "up": "soot"}},
        {"from": [5, 3, 4.5], "to": [11, 6.5, 5.5], "faces": {"all": "torch_flame"}, "flame": True},
        box([5.5, 3, 2], [6.5, 7, 3], "iron_bar"),
        box([9.5, 3, 2], [10.5, 7, 3], "iron_bar"),
    ]
    faces = {"front": "furnace_front", "side": wood, "up": "soot", "down": wood}
    return {"model": "faces", "faces": faces, "parts": {"boxes": boxes}}


def utility_blocks():
    """Entries without the base: prefix."""
    return {
        "anvil": _anvil(),
        "blast_furnace": _blast_furnace(),
        "smoker": _smoker(),
        "lift_pad": entry([box([1, 0, 1], [15, 3, 15], METAL), box([4, 3, 4], [12, 4, 12], GLASS)], METAL),
        "wet_sponge": {"model": "faces", "faces": {"all": "wet_sponge"}},
        "bounce_pad": entry([box([0, 0, 0], [16, 4, 16], WOOD), box([2, 4, 2], [14, 5, 14], METAL)], WOOD),
    }
