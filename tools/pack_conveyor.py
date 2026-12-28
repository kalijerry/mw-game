"""Conveyor belt, mechanical arm, quarry and cobble maker, four ways each, plus the mine gear,
in 1/16 units.

Mirrors the `conveyor`, `robot_arm`, `quarry` and
`cobble_maker` families in `mw_machine::machine_blocks`. The first
variant carries toward +z; each next one is a quarter turn clockwise seen from above. Cargo
rides at half height, so the arm leaves the middle open. Final art is the art owner's.
"""

WAYS = ("", ":east", ":south", ":west")
DIRECTED = ("belt_slats", "belt_rail_top")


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
            faces = face if isinstance(face, dict) else {"all": face}
            # A tile that has a direction is turned with the box (`pack_workshop.TURNS`).
            faces = {k: v + way.replace(":", "_") if v in DIRECTED else v for k, v in faces.items()}
            parts.append({"from": a, "to": b, "faces": faces})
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
    # Iron legs, two steel rails, a slatted belt with a chevron pointing the way, brass rollers.
    belt = [([x, 0, z], [x + 2, 3, z + 2], "rig_cast") for x in (1, 13) for z in (1, 13)]
    rail = {"all": "belt_rail_side", "up": "belt_rail_top", "down": "rig_cast"}
    belt += [([x, 3, 0], [x + 2, 7, 16], rail) for x in (0, 14)]
    belt += [([2, 4, 0], [14, 6, 16], {"all": "rig_cast", "up": "belt_slats"})]
    belt += [([2, 2, z], [14, 4, z + 3], "rig_brass") for z in (2, 11)]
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
    return {**_gear(), **_family("conveyor", belt, "rig_cast"), **_family("robot_arm", arm, "iron_block"),
            **_family("quarry", quarry, "iron_block"),
            **_family("cobble_maker", maker, "coal_block")}
