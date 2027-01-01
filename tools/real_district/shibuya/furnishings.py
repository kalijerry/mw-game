"""Hand-laid shop and reading-room fixtures keyed by the 2025 building IDs."""

MATERIALS = {
    "w": "wood", "d": "black", "p": "white", "y": "yellow", "b": "blue",
    "r": "red", "m": "metal", "g": "gray", "s": "slab", "l": "light",
}

# Floor index, start X/Z, horizontal run (east or south), then rows bottom to top.
RECIPES = {
    "bldg_d47d8aa9-e4f5-4599-9d9a-bc129a12d6a8": (
        (0, 30, -25, "east", ("ddddddd", "dppypdd", "wwwwwww")),
        (0, 31, -28, "east", ("wwwwwww", "ypddppy", "ddddddd")),
        (0, 34, -18, "east", ("www", "pyp")),
        (0, 37, -25, "south", ("ww", "dl")),
    ),
    "bldg_e6e4de58-1a37-4345-8795-6b759771ade6": (
        (0, -48, -31, "east", ("mmmwwmmm", "ssssssss")),
        (0, -47, -35, "east", ("dmmmmmd", "dbmymbd", "w.wl..w")),
        (0, -43, -29, "east", ("gs",)),
    ),
    "bldg_5f7ff4f3-a620-4fd0-a380-3ec46435cd27": (
        (0, -13, -35, "east", ("wsssw",)),
        (0, -10, -37, "east", ("wsw", "d.d")),
        (1, -13, -35, "east", ("wwwwwwww", "dbyrpbyd", "wwwwwwww")),
        (1, -11, -39, "east", ("wwwwww", "rypbry", "wwwwww")),
        (1, -7, -38, "east", ("wssw",)),
        (1, -7, -41, "east", ("wssw",)),
        (1, -6, -40, "east", ("ww", "pl")),
    ),
}


def furnish(entry, route, get):
    """Return whole fixtures that fit the building and clear the finished route."""
    recipe = RECIPES.get(entry["id"])
    if not recipe:
        return {}
    interior = set(map(tuple, entry["interior"]))
    reserved = set(map(tuple, entry.get("stairs", ()))) | set(map(tuple, entry.get("path", ())))
    route_clearance = {(x + dx, y + dy, z + dz) for x, y, z in route
                       for dx, dz in ((0, 0), (0, -1), (1, 0), (0, 1), (-1, 0))
                       for dy in (-1, 0, 1, 2)}
    changes = {}
    for level, x, z, direction, rows in recipe:
        if level >= len(entry["floor_y"]):
            continue
        floor = entry["floor_y"][level]
        dx, dz = (1, 0) if direction == "east" else (0, 1)
        fixture = {(x + index * dx, floor + height, z + index * dz): MATERIALS[mark]
                   for height, row in enumerate(rows, 1) for index, mark in enumerate(row) if mark != "."}
        if all(cell[::2] in interior and cell[::2] not in reserved and cell not in route_clearance
               and cell not in changes and get(*cell) == "air" and get(cell[0], floor, cell[2]) != "air"
               for cell in fixture):
            changes.update(fixture)
    return changes
