"""Conveyor belt, mechanical arm, quarry and cobble maker, four ways each, plus the mine gear,
in 1/16 units.

Mirrors the `conveyor`, `robot_arm`, `quarry` and
`cobble_maker` families in `mw_machine::machine_blocks`. The first
variant carries toward +z; each next one is a quarter turn clockwise seen from above. Cargo
rides at half height, so the arm leaves the middle open. Final art is the art owner's.
"""

WAYS = ("", ":east", ":south", ":west")


def _turn(lo, hi, turns):
    for _ in range(turns):
        lo, hi = [16 - hi[2], lo[1], lo[0]], [16 - lo[2], hi[1], hi[0]]
    return lo, hi


def _family(name, boxes, tex):
    out = {}
    for turns, way in enumerate(WAYS):
        parts = []
        for lo, hi, face in boxes:
            a, b = _turn(lo, hi, turns)
            parts.append({"from": a, "to": b, "faces": {"all": face}})
        out[name + way] = {"feature": "factory", "model": "faces", "render": "cutout",
                           "faces": {"all": tex}, "parts": {"boxes": parts}}
    return out


def _gear():
    """Mine fan, pump, hoist and underground crusher: whole cells with no facing."""
    frame = [([x, 0, z], [x + 2, 16, z + 2], "iron_block") for x in (0, 14) for z in (0, 14)]
    frame += [([0, 0, 0], [16, 3, 16], "iron_block")]
    fan = frame + [([2, 7, 7], [14, 9, 9], "coal_block"), ([7, 2, 7], [9, 14, 9], "coal_block"),
                   ([5, 5, 6], [11, 11, 10], "iron_block"), ([0, 14, 0], [16, 16, 16], "planks")]
    pump = frame + [([4, 3, 4], [12, 11, 12], "iron_block"), ([7, 11, 7], [9, 16, 9], "coal_block"),
                    ([7, 5, 12], [9, 8, 16], "coal_block"), ([7, 5, 0], [9, 8, 4], "coal_block")]
    hoist = frame + [([2, 13, 6], [14, 15, 10], "planks"), ([5, 9, 5], [11, 13, 11], "iron_block"),
                     ([7, 3, 7], [9, 9, 9], "coal_block"), ([4, 3, 4], [12, 6, 12], "planks")]
    # A derrick with a thin bit running down through the floor.
    probe = [([x, 0, z], [x + 2, 12, z + 2], "iron_block") for x in (2, 12) for z in (2, 12)]
    probe += [([2, 12, 2], [14, 14, 14], "planks"), ([6, 14, 6], [10, 16, 10], "iron_block"),
              ([7, 0, 7], [9, 12, 9], "coal_block")]
    # Two toothed rolls under a hopper.
    crusher = frame + [([0, 13, 0], [16, 16, 3], "planks"), ([0, 13, 13], [16, 16, 16], "planks"),
                       ([3, 6, 3], [7, 11, 13], "coal_block"), ([9, 6, 3], [13, 11, 13], "coal_block"),
                       ([2, 8, 7], [14, 9, 9], "iron_block")]
    return {name: {"feature": "factory", "model": "faces", "render": "cutout",
                   "faces": {"all": "iron_block"},
                   "parts": {"boxes": [{"from": a, "to": b, "faces": {"all": t}} for a, b, t in boxes]}}
            for name, boxes in (("mine_fan", fan), ("mine_pump", pump), ("mine_hoist", hoist),
                                ("mine_crusher", crusher),
                                ("mine_probe", probe))}


def conveyor_models():
    """Entries without the base: prefix."""
    belt = [([x, 0, z], [x + 2, 4, z + 2], "iron_block") for x in (1, 13) for z in (1, 13)]
    belt += [([2, 4, 0], [14, 6, 16], "coal_block"),
             ([0, 3, 0], [2, 7, 16], "iron_block"), ([14, 3, 0], [16, 7, 16], "iron_block")]
    # A chevron pointing the way the cargo goes.
    belt += [([4, 6, 5], [6, 7, 7], "planks"), ([10, 6, 5], [12, 7, 7], "planks"),
             ([6, 6, 7], [10, 7, 10], "planks")]
    arm = [([1, 0, 1], [15, 3, 15], "iron_block"),
           ([0, 3, 6], [2, 14, 10], "iron_block"), ([14, 3, 6], [16, 14, 10], "iron_block"),
           ([2, 12, 7], [14, 14, 9], "planks"), ([7, 14, 2], [9, 16, 15], "iron_block"),
           ([7, 11, 12], [9, 14, 14], "coal_block"), ([5, 10, 12], [11, 11, 14], "iron_block")]
    # Four legs, a deck and a drill hanging through the middle; the chute points forward.
    quarry = [([x, 0, z], [x + 3, 10, z + 3], "iron_block") for x in (0, 13) for z in (0, 13)]
    quarry += [([0, 10, 0], [16, 13, 16], "planks"), ([5, 13, 5], [11, 16, 11], "iron_block"),
               ([7, 2, 7], [9, 10, 9], "iron_block"), ([6, 0, 6], [10, 2, 10], "coal_block"),
               ([6, 7, 11], [10, 10, 16], "iron_block")]
    # A stone box with water on one side, lava on the other and a chute pointing forward.
    maker = [([0, 0, 0], [16, 4, 16], "iron_block"), ([0, 4, 0], [4, 14, 16], "water"),
             ([12, 4, 0], [16, 14, 16], "lava"), ([4, 4, 0], [12, 10, 10], "coal_block"),
             ([0, 14, 0], [16, 16, 16], "iron_block"), ([5, 4, 10], [11, 8, 16], "iron_block")]
    return {**_gear(), **_family("conveyor", belt, "iron_block"), **_family("robot_arm", arm, "iron_block"),
            **_family("quarry", quarry, "iron_block"),
            **_family("cobble_maker", maker, "coal_block")}
