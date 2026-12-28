"""Creature skins: six flat colour tiles per species (coat, under, trim, dark,
accent, eye), matched by the part tables of the client's creature models. The
shapes carry the design, so each tile is a calm colour with sparse patches.
All colours and figures are original to this pack."""
from pack_canvas import Canvas
from pack_fauna import PALETTE
from pack_palette import h, ramp
from pack_sentinel import sentinel_tiles
from pack_warden import draw as draw_skin, skin, warden_tiles

_SLOTS = ("coat", "under", "trim", "dark", "accent", "eye")

# One (base, lighter/darker spread) entry per slot.
_SPECIES = {
    "hound": ("#c08a4e", "#ecd9b4", "#d9b34a", "#3b2a22", "#a8432c", "#1c1a18"),
    "dairy": ("#e8e0cf", "#d99c94", "#cdb98a", "#4a3a30", "#6e4a34", "#1c1a18"),
    "fowl": ("#ece6da", "#d6cbb4", "#c9402e", "#2e2a28", "#e59a2c", "#1c1a18"),
    "shocker": ("#c7a555", "#e0c983", "#6f6a5e", "#3c3a36", "#b4673a", "#8ff0ff"),
    "blinker": ("#2d2547", "#4a3d72", "#5c4a8a", "#191428", "#7a62b4", "#d59bff"),
    "fleece": ("#f0ede5", "#dec7ae", "#9c928a", "#403a36", "#f8f4e8", "#221c18"),
}


# Patterned species: five-step ramps per slot, painted as bands, plates and facets.
_PATTERNED = {
    "crawler": (("#1f3b40", "#2c545a", "#3b6c71", "#528589", "#73a3a3"),
                ("#7a5a38", "#a37c4d", "#c59f68", "#dcbc85", "#eed6a6"),
                ("#3c3a40", "#57545a", "#77726f", "#97908a", "#bab2a6"),
                ("#14100e", "#221b17", "#332922", "#45382e", "#58483b"),
                ("#7a3d0a", "#b25f0c", "#e38a14", "#ffb52e", "#ffe08a"),
                ("#2fbcd6", "#4fdbe8", "#8cf1f4", "#c4fbfb", "#f0ffff")),
    "glider": (("#231d45", "#332b60", "#46397c", "#5c4c98", "#7966b2"),
               ("#a8927a", "#cbb598", "#e6d3b4", "#f4e6cb", "#fff6e2"),
               ("#5a3f7a", "#7a589c", "#9c76bc", "#bd97d6", "#dcbcec"),
               ("#0f0c20", "#19142f", "#241d42", "#302756", "#40356c"),
               ("#6e4310", "#a46a18", "#d79426", "#f5b83c", "#ffdc7c"),
               ("#f08a10", "#ffaa1c", "#ffc62e", "#ffe05c", "#fff4a8")),
}


def _stone(tones):
    """One calm slab: lit top and left edge, a short crack and a few chips."""
    def paint(c):
        c.rect(0, 0, 16, 16, tones[2])
        c.rect(0, 0, 16, 1, tones[3])
        c.rect(0, 0, 1, 16, tones[3])
        for x, y, w, h_ in ((4, 3, 2, 1), (6, 4, 1, 2), (10, 9, 3, 1), (2, 11, 1, 1), (13, 2, 1, 1)):
            c.rect(x, y, x + w, y + h_, tones[1])
    return paint


def _painters(species, ramps):
    tones = [ramp(*r) for r in ramps]
    painters = skin(*tones)
    if species == "crawler":
        painters[:4] = [_stone(t) for t in tones[:4]]
    return painters


def _shade(colour, k):
    rgb = [int(colour[i:i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join(f"{max(0, min(255, round(v * k))):02x}" for v in rgb)


def _tile(colour, seed):
    colors = ramp(*(_shade(colour, k) for k in (0.82, 0.91, 1.0, 1.07, 1.14)))

    def draw(size):
        c = Canvas(size)
        c.rect(0, 0, 16, 16, colors[2])
        for y in range(0, 16, 2):
            for x in range(0, 16, 2):
                v = h(x, y, seed)
                if v < 0.12 or v > 0.88:
                    c.rect(x, y, x + 2, y + 2, colors[1 if v < 0.5 else 3])
        c.rect(0, 14, 16, 16, colors[1])
        return c.image()

    return draw


def creature_tiles(size):
    """Every creature skin tile by name, drawn natively at `size`."""
    out = {}
    for n, (species, colours) in enumerate(_SPECIES.items()):
        for k, (slot, colour) in enumerate(zip(_SLOTS, colours)):
            out[f"creature_{species}_{slot}"] = _tile(colour, 500 + n * 10 + k)(size)
    for n, (name, colour) in enumerate(PALETTE.items()):
        out[f"creature_c_{name}"] = _tile(colour, 700 + n)(size)
    for species, ramps in _PATTERNED.items():
        out.update(draw_skin(species, _SLOTS, _painters(species, ramps), size))
    out.update(warden_tiles(size))
    out.update(sentinel_tiles(size))
    out["creature_hurt"] = _tile("#d2483a", 590)(size)
    return out
