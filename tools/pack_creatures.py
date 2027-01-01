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
    "shocker": (("#2e3346", "#414862", "#576080", "#6f7a9c", "#8d99b8"),
                ("#8a826e", "#aca48e", "#cbc4ae", "#e2dcc8", "#f4efdf"),
                ("#5e3f16", "#93671f", "#c79632", "#e8c255", "#fae596"),
                ("#101018", "#1a1b26", "#252736", "#333649", "#444860"),
                ("#5a2a18", "#85422a", "#b4603a", "#d5845a", "#efb08a"),
                ("#2fbcd6", "#4fdbe8", "#8cf1f4", "#c4fbfb", "#f0ffff")),
    "blinker": (("#1d1838", "#2a2352", "#3a3170", "#4d4290", "#6658b0"),
                ("#8d84b4", "#aaa2cc", "#c7c0e2", "#ddd8f0", "#f1eefc"),
                ("#14606a", "#1e858c", "#2fabac", "#62cfc6", "#a8ece0"),
                ("#07060e", "#0d0b18", "#141124", "#1d1933", "#282344"),
                ("#7a5a1c", "#a98228", "#d5ab3e", "#efcd66", "#fbe9a6"),
                ("#b56cf0", "#c98cff", "#dcb0ff", "#edd4ff", "#fbf2ff")),
    "wanderer": (("#2b1d12", "#40291a", "#5a3c25", "#765133", "#946b46"),
                 ("#6d5a3c", "#8f7a54", "#b19a6e", "#ccb78c", "#e3d3ac"),
                 ("#263a16", "#395521", "#50732f", "#6c9341", "#8fb45a"),
                 ("#110d09", "#1d160f", "#2a2016", "#3a2c1f", "#4d3b2a"),
                 ("#7a4a22", "#a8692f", "#d18c42", "#eaaf63", "#f8d394"),
                 ("#f08a10", "#ffaa1c", "#ffc62e", "#ffe05c", "#fff4a8")),
    "archer": (("#13261f", "#1d392e", "#294e3f", "#386652", "#4c8168"),
               ("#7d6a4c", "#a18c66", "#c3ad84", "#dbc8a2", "#eee0c2"),
               ("#3a2314", "#55341e", "#73482a", "#926039", "#b07c4e"),
               ("#0c0d10", "#15171c", "#20232a", "#2d3139", "#3c414b"),
               ("#6e3010", "#9d4718", "#cc6524", "#e8893c", "#f7b066"),
               ("#2fbcd6", "#4fdbe8", "#8cf1f4", "#c4fbfb", "#f0ffff")),
    "wandering_trader": (("#1f4d50", "#2a6366", "#357a7c", "#479294", "#63aaab"),
                         ("#a9795a", "#c4936f", "#d9ab86", "#e8c09d", "#f3d5b8"),
                         ("#3d2616", "#553620", "#6e482c", "#895c3a", "#a5744c"),
                         ("#1a1310", "#261c17", "#33261f", "#433329", "#554236"),
                         ("#8a3a14", "#b4511c", "#d86c27", "#ee8c3e", "#fbb263"),
                         ("#f08a10", "#ffaa1c", "#ffc62e", "#ffe05c", "#fff4a8")),
    "pack_beast": (("#6a4b30", "#83603f", "#9c7750", "#b38e63", "#c9a67a"),
                   ("#b49c78", "#cbb591", "#dfcca9", "#eddec0", "#f8eed8"),
                   ("#43301f", "#5b422a", "#745637", "#8d6b46", "#a78358"),
                   ("#150f0c", "#201813", "#2d221b", "#3d2f25", "#4f3e31"),
                   ("#7a1f22", "#9d2c2c", "#bd3d36", "#d65a48", "#e87f68"),
                   ("#f08a10", "#ffaa1c", "#ffc62e", "#ffe05c", "#fff4a8")),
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
    # Hide, cloth and stone stay calm; horns and feathers keep their bands.
    calm = {"crawler": (0, 1, 2, 3), "shocker": (0, 1, 3), "blinker": (0, 1, 3),
            "wanderer": (0, 1, 3), "archer": (0, 1, 3),
            "wandering_trader": (0, 1, 2, 3), "pack_beast": (0, 1, 2, 3)}
    for k in calm.get(species, ()):
        painters[k] = _stone(tones[k])
    return painters


# The eight blanket colours, in the order of the village rules' colour index.
_BLANKETS = ("#b8352f", "#2f62b0", "#3f8a43", "#d6a52a", "#7a46a8", "#1f8c8a", "#d5672a", "#cdc6b8")


def _blanket(colour):
    """Woven stripes: a dark hem, two light threads and a row of stitches."""
    base, dark, light = colour, _shade(colour, 0.68), _shade(colour, 1.3)

    def draw(size):
        c = Canvas(size)
        c.rect(0, 0, 16, 16, base)
        for y, tone in ((0, dark), (5, light), (10, light), (15, dark)):
            c.rect(0, y, 16, y + 1, tone)
        for x in range(1, 16, 4):
            c.rect(x, 7, x + 2, 9, dark)
        return c.image()

    return draw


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
    for n, colour in enumerate(_BLANKETS):
        out[f"creature_pack_beast_blanket_{n}"] = _blanket(colour)(size)
    out.update(warden_tiles(size))
    out.update(sentinel_tiles(size))
    out["creature_hurt"] = _tile("#d2483a", 590)(size)
    return out
