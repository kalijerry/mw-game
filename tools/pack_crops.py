"""Open-field crops besides wheat: four stages each, crossed planes, one tile a stage."""
from pack_palette import ramp
from pack_plants import Cutout, blade, ellipse

LEAF = ramp("#2c521c", "#44732a", "#5f9136", "#82b048", "#a9cf66")
DARK = ramp("#1f4426", "#2f6233", "#448041", "#629f55", "#8cc174")
BLUE = ramp("#2e5a4c", "#417660", "#5b9678", "#80b694", "#aed6b4")
GOLD = ramp("#8a5a1a", "#b07a26", "#cf9a36", "#e8bc52", "#f8dc84")
PALE = ramp("#6e6440", "#968a5a", "#bcae74", "#d8cc94", "#efe6bc")
RED = ramp("#6e120e", "#98221a", "#c23628", "#e2563c", "#f88a68")
ORANGE = ramp("#8a3a08", "#b85810", "#e0781c", "#f89c38", "#ffc474")
PURPLE = ramp("#321848", "#4c2868", "#6a3c8c", "#8c5cac", "#b488cc")
WHITE = ramp("#8c8c84", "#b0b0a8", "#d0d0c8", "#e8e8e0", "#fafaf4")

SKY = ramp("#24406e", "#38609a", "#5486c4", "#7cacdc", "#b4d4f4")
CYAN = ramp("#0c5a58", "#14827a", "#28b4a4", "#5ce0c8", "#b4fcec")
BROWN = ramp("#3a2010", "#58341a", "#7a4c28", "#9c683c", "#c49060")

# name: (kind, foliage, produce)
CROPS = {
    "rye": ("grain", BLUE, PALE), "rice": ("droop", LEAF, PALE), "maize": ("maize", LEAF, GOLD),
    "carrot": ("root", LEAF, ORANGE), "potato": ("flower", DARK, WHITE), "cabbage": ("head", BLUE, LEAF),
    "bean": ("pod", LEAF, LEAF), "pumpkin": ("gourd", DARK, ORANGE), "melon": ("gourd", LEAF, DARK),
    "tomato": ("bush", DARK, RED), "chili": ("pepper", LEAF, RED), "fiber": ("grain", DARK, PALE), "berry": ("bush", DARK, PURPLE),
    "coffee": ("bush", DARK, RED), "tea": ("tuft", DARK, LEAF), "hops": ("vine", LEAF, PALE),
    "grape": ("vine", LEAF, PURPLE), "cane": ("cane", LEAF, PALE), "flax": ("bloom", BLUE, SKY),
    "bamboo": ("cane", DARK, LEAF), "cactus": ("cactus", DARK, RED), "glowcap": ("shroom", PALE, CYAN),
    "cocoa": ("pepper", DARK, BROWN), "peanut": ("root", DARK, PALE), "cucumber": ("pod", DARK, DARK),
    "garlic": ("root", BLUE, WHITE), "leek": ("tuft", BLUE, WHITE), "beet": ("root", DARK, RED),
    "barley": ("grain", LEAF, GOLD), "cotton": ("bloom", DARK, WHITE), "sunseed": ("sun", LEAF, GOLD),
    "herb": ("tuft", BLUE, PURPLE), "shroom": ("shroom", PALE, BROWN),
}
# Height of the tallest tip at each stage (0 is the top of the tile).
TOPS = (12.0, 9.0, 6.0, 4.0)


def stalks(c, stage, top, leaf, ear, droop):
    for i, x in enumerate((2.5, 6.0, 9.5, 13.0)):
        lean = (-1.2, 0.8, -0.6, 1.1)[i] * (1.8 if droop and stage > 1 else 1.0)
        tip = top + (i % 3) * 0.9
        blade(c, x, tip, leaf if stage < 3 else PALE, lean, 2.0)
        if stage >= 2:
            half = 1.3 if stage == 2 else 2.0
            cy = tip + half + (1.0 if droop else 0.0)
            ellipse(c, x + lean * 0.9, cy, 0.9, half, ear[2] if stage == 2 else ear[3])
            ellipse(c, x + lean * 0.9 - 0.2, cy - half * 0.3, 0.45, half * 0.4, ear[4])


def maize(c, stage, top, leaf, ear):
    for x, lean in ((4.5, -1.0), (11.5, 1.0)):
        blade(c, x, top - 1.5 if stage == 3 else top, leaf, 0.0, 2.2)
        for k in range(stage + 1):
            y = 14.0 - k * 2.8
            blade(c, x, max(top, y - 2.0), leaf, lean * (3.0 if k % 2 else -3.0), 2.0, base=y + 1.5)
        if stage >= 2:
            ellipse(c, x + lean, 8.5, 1.1, 1.6 + stage * 0.4, ear[2])
            if stage == 3:
                for k in range(4):
                    ellipse(c, x + lean - 0.2, 6.8 + k * 1.1, 0.6, 0.45, ear[4])


def leaves(c, stage, top, leaf):
    for i, x in enumerate((3.0, 6.0, 8.5, 11.0, 13.5)):
        blade(c, x, top + (i * 7 % 4) * 0.8, leaf, (-2.0, -0.8, 0.2, 1.0, 2.0)[i], 2.6)


def bush(c, stage, top, leaf):
    blade(c, 8.0, top, leaf, 0.0, 1.6)
    spread = 2.0 + stage * 1.1
    for dx, dy, r in ((0.0, 0.0, 1.0), (-0.8, 0.45, 0.85), (0.8, 0.45, 0.85), (-0.35, -0.5, 0.75), (0.45, -0.45, 0.7)):
        cx, cy = 8.0 + dx * spread, (top + 16.0) / 2 + 1.0 + dy * spread
        ellipse(c, cx, cy, spread * r * 0.75, spread * r * 0.65, leaf[1])
        ellipse(c, cx - 0.4, cy - 0.5, spread * r * 0.5, spread * r * 0.4, leaf[2])


def fruit(c, x, y, r, col):
    ellipse(c, x, y, r, r, col[1])
    ellipse(c, x - r * 0.25, y - r * 0.25, r * 0.6, r * 0.6, col[3])


def cane(c, stage, top, leaf, joint):
    for i, x in enumerate((3.5, 8.0, 12.5)):
        tip = max(0.5, top - 3.0) + (i % 2) * 1.5
        blade(c, x, tip, leaf, 0.0, 2.4)
        for k in range(stage + 1):
            y = 13.5 - k * 3.2
            if y > tip + 1.0:
                ellipse(c, x, y, 1.3, 0.45, joint[3])
                blade(c, x, y - 2.5, leaf, 2.8 if (i + k) % 2 else -2.8, 1.4, base=y)


def cactus(c, stage, top, skin, flower):
    top = 16.0 - (16.0 - top) * 0.75
    ellipse(c, 8.0, (top + 16.0) / 2, 2.6, (16.0 - top) / 2, skin[2])
    ellipse(c, 7.2, (top + 16.0) / 2, 0.9, (16.0 - top) / 2 - 0.6, skin[3])
    if stage >= 2:
        for x, y in ((4.0, 10.5), (12.0, 9.0)):
            ellipse(c, x, y, 1.5, 2.6, skin[1])
        ellipse(c, 8.0, top, 1.4, 1.2, flower[3] if stage == 3 else skin[4])


def shrooms(c, stage, stem, cap):
    for x, h, r in ((4.0, 3.0, 2.2), (11.5, 4.0, 2.6), (8.0, 2.0, 1.7))[: max(1, stage)]:
        high = h * (0.6 + stage * 0.45)
        ellipse(c, x, 16.0 - high / 2, 0.7, high / 2, stem[3])
        ellipse(c, x, 16.0 - high, r * (0.45 + stage * 0.2), r * 0.6, cap[2])
        ellipse(c, x - 0.5, 15.5 - high, r * 0.35, r * 0.25, cap[4])


def crop(size, name, stage):
    kind, leaf, produce = CROPS[name]
    c = Cutout(size)
    top = TOPS[stage]
    if kind in ("grain", "droop"):
        stalks(c, stage, top, leaf, produce, kind == "droop")
    elif kind == "maize":
        maize(c, stage, max(1.0, top - 3.0), leaf, produce)
    elif kind in ("root", "flower"):
        leaves(c, stage, top + 1.0, leaf)
        if kind == "root" and stage >= 2:
            for x in (4.5, 8.0, 11.5):
                ellipse(c, x, 15.2, 0.9 + (stage - 2) * 0.4, 1.0 + (stage - 2) * 0.7, produce[2])
        if kind == "flower" and stage == 3:
            for x, y in ((4.0, 7.0), (8.5, 5.0), (12.0, 7.5)):
                fruit(c, x, y, 1.1, produce)
                ellipse(c, x, y, 0.4, 0.4, GOLD[3])
    elif kind == "head":
        leaves(c, stage, 16.0 - (16.0 - top) * 0.6, leaf)
        if stage >= 1:
            fruit(c, 8.0, 15.0 - stage * 1.3, 1.2 + stage * 1.2, produce)
    elif kind == "pod":
        for x, lean in ((4.0, 1.0), (8.0, -1.2), (12.0, 0.8)):
            blade(c, x, top, leaf, lean, 1.2)
            for k in range(stage + 1):
                y = 14.0 - k * 2.6
                ellipse(c, x + (1.4 if k % 2 else -1.4), y, 1.5, 1.0, leaf[2], 0.4)
                if stage == 3 and k % 2 == 0:
                    ellipse(c, x + 1.0, y + 0.8, 0.55, 2.0, leaf[4], -0.2)
    elif kind == "gourd":
        for x, y in ((3.0, 13.0), (12.5, 12.0), (7.5, 11.0), (10.0, 14.5), (5.0, 14.5))[: stage + 2]:
            ellipse(c, x, y, 2.4, 1.6, leaf[1])
            ellipse(c, x - 0.5, y - 0.4, 1.4, 0.9, leaf[3])
        if stage >= 2:
            r = 2.2 if stage == 2 else 3.8
            fruit(c, 8.0, 16.0 - r, r, produce if stage == 3 else LEAF)
            for k in (-1, 1):
                ellipse(c, 8.0 + k * r * 0.45, 16.0 - r, 0.25, r * 0.85, (produce if stage == 3 else LEAF)[1])
    elif kind == "cane":
        cane(c, stage, top, leaf, produce)
    elif kind == "cactus":
        cactus(c, stage, top, leaf, produce)
    elif kind == "shroom":
        shrooms(c, stage, leaf, produce)
    elif kind in ("tuft", "bloom", "sun"):
        leaves(c, stage, top + 1.5 if kind == "tuft" else top, leaf)
        if kind == "tuft" and stage == 3:
            for x, y in ((3.5, 6.0), (8.0, 4.5), (12.5, 6.5)):
                ellipse(c, x, y, 0.8, 1.6, produce[3])
        if kind == "bloom" and stage >= 2:
            r = 1.0 if stage == 2 else 1.6
            for x, y in ((4.5, 6.5), (9.0, 4.5), (12.0, 8.0), (7.0, 9.5)):
                fruit(c, x, y, r, produce)
        if kind == "sun" and stage >= 2:
            r = 2.2 if stage == 2 else 3.6
            blade(c, 8.0, top, leaf, 0.0, 1.8)
            fruit(c, 8.0, top + r * 0.6, r, produce)
            ellipse(c, 8.0, top + r * 0.6, r * 0.45, r * 0.45, BROWN[2])
    elif kind == "vine":
        for x, lean in ((4.0, 1.5), (12.0, -1.5)):
            blade(c, x, top - 1.0, BROWN, lean, 1.0)
        for k in range(stage + 1):
            for x in (3.5, 8.0, 12.5):
                ellipse(c, x + (k % 2), 13.0 - k * 2.8, 2.0, 1.2, leaf[2])
        if stage >= 2:
            col = produce if stage == 3 else LEAF
            for x, y in ((5.5, 8.0), (10.5, 10.5)):
                for dx, dy in ((-0.8, 0.0), (0.8, 0.0), (0.0, 1.4), (0.0, -0.2)):
                    fruit(c, x + dx, y + dy, 1.0, col)
    elif kind == "pepper":
        bush(c, stage, top, leaf)
        if stage >= 2:
            for x, y in ((4.5, 11.0), (7.5, 8.5), (10.5, 11.5), (12.0, 9.5)):
                col = produce if stage == 3 else LEAF
                ellipse(c, x, y + 1.0, 0.65, 1.9, col[2], 0.3)
                ellipse(c, x - 0.15, y + 0.4, 0.3, 0.8, col[4], 0.3)
    else:
        bush(c, stage, top, leaf)
        if stage >= 2:
            col = produce if stage == 3 else LEAF
            for x, y in ((5.0, 11.5), (10.5, 10.0), (8.0, 13.0), (7.0, 8.0), (11.5, 13.0))[: stage + 2]:
                fruit(c, x, y, 1.0 if stage == 2 else 1.5, col if stage == 3 else PALE)
    return c.image()


def crop_names():
    return [f"crop_{name}_s{i + 1}" for name in CROPS for i in range(4)]


def crop_tiles(size):
    return {f"crop_{name}_s{i + 1}": crop(size, name, i) for name in CROPS for i in range(4)}
