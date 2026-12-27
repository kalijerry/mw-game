"""The graded press, the oven that relieves a blank between stages, and the constraint furnace whose coils
ring the hot zone. One block each; ovens stand against any side of the press."""

from pack_rig_kit import box, drum, group, lamp, rig


def machine(*body):
    """A one-block machine on a plinth, with the usual status lamp."""
    return rig((1, 1, 1), group([box(0, 0, 0, 16, 2, 16, "graphite")] + list(body)), *lamp(14, 13, 14))


def press():
    """Four columns, a heavy crosshead and a ram over the sleeve."""
    posts = [box(x, 2, z, x + 2, 13, z + 2, "bright") for x in (1, 13) for z in (1, 13)]
    head = [box(0, 13, 0, 16, 16, 16, "steel_rivet"), drum("y", (8, 0, 8), 3, (8, 13), "steel")]
    return machine(*posts, *head, drum("y", (8, 0, 8), 4, (2, 7), "copper"))


def oven():
    """A squat box with a glowing slot on two sides."""
    slots = [box(3, 5, z, 13, 8, z + 1, "lamp_amber") for z in (0.5, 14.5)]
    return machine(box(1, 2, 1, 15, 12, 15, "steel_rivet"), box(5, 12, 5, 11, 15, 11, "graphite"), *slots)


def furnace():
    """A tall white vessel inside three copper coils."""
    coils = [drum("y", (8, 0, 8), 7, (y, y + 2), "copper") for y in (3, 7, 11)]
    return machine(drum("y", (8, 0, 8), 5, (2, 15), "white"), *coils, box(6, 5, 0.5, 10, 7, 2, "lamp_amber"))


RIGS = {"staged_press": press, "relief_oven": oven, "constraint_furnace": furnace}
BLOCKS = {"dense_press": "staged_press", "relief_oven": "relief_oven", "constraint_furnace": "constraint_furnace"}
CELLS = "shape"
