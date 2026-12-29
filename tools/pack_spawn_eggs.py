"""Generate original 16x16 spawn egg icons, per-item icon manifests, and lang modules.

Reads species records directly from `crates/mw-fauna/data/*.json` and shares colours
with `pack_fauna`, `pack_creatures`, `pack_sentinel`, `pack_warden`, and `pack_villager`.
Does not touch frozen `models/icons.json` or `lang/{zh_cn,en_us}.txt`.
"""

import json
from pathlib import Path
from PIL import Image

from pack_fauna import DATA as FAUNA_DATA, PALETTE

ROOT = Path(__file__).resolve().parent.parent
PACK = ROOT / "assets" / "packs" / "default"

# Original egg mask on a 16x16 pixel grid (12 px wide, 14 px tall, tapered crown).
_EGG_ROWS = (
    (6, 10),
    (5, 11),
    (4, 12),
    (3, 13),
    (3, 13),
    (2, 14),
    (2, 14),
    (2, 14),
    (2, 14),
    (2, 14),
    (3, 13),
    (3, 13),
    (4, 12),
    (6, 10),
)

# Extra non-fauna creatures: (slug, zh_name, en_name, style, 6 hex colours).
# Colours align with pack_creatures, pack_sentinel, pack_warden, and pack_villager.
_EXTRA_CREATURES = (
    ("animal_dairy", "乳牛", "Dairy Cow", "livestock",
     ("#e8e0cf", "#d99c94", "#cdb98a", "#4a3a30", "#6e4a34", "#1c1a18")),
    ("animal_fowl", "家禽", "Poultry", "livestock",
     ("#ece6da", "#d6cbb4", "#c9402e", "#2e2a28", "#e59a2c", "#1c1a18")),
    ("animal_fleece", "绒羊", "Wool Sheep", "livestock",
     ("#f0ede5", "#dec7ae", "#9c928a", "#403a36", "#f8f4e8", "#221c18")),
    ("fauna_work_hound", "工作犬", "Work Hound", "small_beasts",
     ("#c08a4e", "#ecd9b4", "#d9b34a", "#3b2a22", "#a8432c", "#1c1a18")),
    ("mob_wanderer", "僵尸", "Zombie", "hostile",
     ("#5a3c25", "#b19a6e", "#50732f", "#2a2016", "#d18c42", "#ffc62e")),
    ("mob_wanderer_ranged", "骷髅", "Skeleton", "hostile",
     ("#294e3f", "#c3ad84", "#73482a", "#20232a", "#cc6524", "#8cf1f4")),
    ("mob_shocker", "震荡者", "Shocker", "hostile",
     ("#576080", "#cbc4ae", "#c79632", "#252736", "#b4603a", "#8cf1f4")),
    ("mob_blinker", "瞬移幼体", "Blinker", "hostile",
     ("#3a3170", "#c7c0e2", "#2fabac", "#141124", "#d5ab3e", "#dcb0ff")),
    ("mob_crawler", "爬行者", "Crawler", "hostile",
     ("#3b6c71", "#c59f68", "#77726f", "#332922", "#e38a14", "#8cf1f4")),
    ("mob_glider", "翼行者", "Glider", "hostile",
     ("#46397c", "#e6d3b4", "#9c76bc", "#241d42", "#d79426", "#ffc62e")),
    ("pack_beast", "饰毯驮兽", "Decorated Pack Beast", "people",
     ("#8c6d4e", "#d8c3a5", "#9f4636", "#3d2f24", "#d9b34a", "#1c1a18")),
    ("rift_sentinel", "裂隙守卫", "Rift Sentinel", "hostile",
     ("#342c35", "#59191a", "#9a5526", "#1e1a21", "#e35f12", "#ffb52e")),
    ("sanctum_warden", "界核守卫", "Sanctum Warden", "hostile",
     ("#c3bcb6", "#2e2a57", "#c79632", "#1e1b36", "#2398ac", "#8cf1f4")),
    ("villager", "村民", "Villager", "people",
     ("#2b7269", "#cfc4a8", "#bd9640", "#3a2e22", "#e8b98e", "#281e1a")),
    ("wanderer", "游荡者", "Wanderer", "people",
     ("#6d5a3c", "#b8a27a", "#4a6b48", "#2d241b", "#d1a354", "#1c1a18")),
    ("wandering_trader", "流浪商人", "Wandering Trader", "people",
     ("#355c7d", "#d8c8a8", "#c9963a", "#1f2b38", "#b4453a", "#1c1a18")),
)


def _rgb(hex_color):
    return tuple(int(hex_color[i:i + 2], 16) for i in (1, 3, 5))


def _mul(rgb, k):
    return tuple(max(0, min(255, round(v * k))) for v in rgb) + (255,)


def _mix(a, b, t):
    return tuple(round(a[i] * (1.0 - t) + b[i] * t) for i in range(3)) + (255,)


def _egg_pixels():
    inside = set()
    for i, (x0, x1) in enumerate(_EGG_ROWS):
        y = i + 1
        for x in range(x0, x1):
            inside.add((x, y))
    return inside


_INSIDE = _egg_pixels()
_INTERIOR = {
    (x, y) for (x, y) in _INSIDE
    if all((x + dx, y + dy) in _INSIDE for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)))
}


def _pattern_dots(style, seed):
    """Return list of `(x, y, slot_idx)` interior marks distinctive to each family."""
    shift = seed % 3
    if style == "hoofed":
        return [
            (4 + shift % 2, 5, 1), (5 + shift % 2, 5, 1), (4, 6, 1),
            (9, 7, 2), (10, 7, 2), (10, 8, 2),
            (6, 10, 4), (7, 10, 4), (7, 11, 1),
            (5, 8, 3), (11, 10, 4),
        ]
    if style == "predators":
        return [
            (4, 5, 3), (5, 6, 3), (6, 7, 3),
            (9, 5, 3), (10, 6, 3), (11, 7, 3),
            (4, 9, 4), (5, 10, 4), (6, 11, 3),
            (8, 10, 1), (9, 11, 1), (10, 9, 4),
        ]
    if style == "shore_small":
        return [
            (5, 5, 4), (8, 5, 2), (10, 6, 4),
            (4, 8, 2), (6, 8, 4), (8, 8, 2), (10, 8, 4),
            (5, 10, 1), (7, 10, 1), (9, 10, 1), (11, 10, 2),
        ]
    if style == "ground_birds":
        return [
            (5, 6, 2), (6, 7, 2), (7, 8, 4), (8, 8, 4), (9, 7, 2), (10, 6, 2),
            (6, 10, 1), (7, 11, 1), (8, 11, 1), (9, 10, 1),
            (7, 4, 4), (8, 4, 4),
        ]
    if style == "hostile":
        return [
            (4, 7, 2), (5, 7, 2), (6, 7, 2), (7, 7, 2), (8, 7, 2), (9, 7, 2), (10, 7, 2), (11, 7, 2),
            (5, 5, 5), (6, 5, 5), (9, 5, 5), (10, 5, 5),
            (6, 10, 4), (7, 11, 3), (9, 10, 4), (10, 9, 3),
        ]
    if style == "people":
        return [
            (4, 8, 2), (5, 8, 2), (6, 8, 2), (7, 8, 4), (8, 8, 4), (9, 8, 2), (10, 8, 2), (11, 8, 2),
            (4, 9, 1), (5, 9, 1), (10, 9, 1), (11, 9, 1),
            (7, 5, 4), (8, 5, 4),
        ]
    # small_beasts and livestock: soft rounded spots & belly crescent
    return [
        (5 + shift % 2, 5, 4), (6 + shift % 2, 5, 4),
        (9, 6, 1), (10, 6, 1), (10, 7, 1),
        (4, 9, 2), (5, 9, 2), (5, 10, 2),
        (8, 10, 4), (9, 10, 4), (7, 12, 1), (8, 12, 1),
    ]


def draw_egg(colors, style, seed):
    """Render one original 16x16 RGBA spawn egg image from six creature colours."""
    slots = [_rgb(c) for c in colors]
    coat, dark = slots[0], slots[3]
    outline = _mix(coat, dark, 0.72)
    if sum(outline[:3]) > 390:
        outline = _mul(outline[:3], 0.55)
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    px = img.load()
    for (x, y) in _INSIDE:
        if (x, y) not in _INTERIOR:
            px[x, y] = outline
            continue
        # Simple diagonal shading from upper-left light source.
        light = 1.12 - ((x - 3) * 0.018 + (y - 3) * 0.022)
        px[x, y] = _mul(coat, light)
    for x, y, slot_idx in _pattern_dots(style, seed):
        if (x, y) in _INTERIOR:
            px[x, y] = _mul(slots[slot_idx], 1.04)
    # Crisp 2px specular highlight on the upper-left shell curve.
    for x, y in ((5, 4), (5, 5), (6, 3)):
        if (x, y) in _INTERIOR:
            px[x, y] = _mix(px[x, y][:3], (255, 255, 255), 0.38)
    return img


def all_creatures():
    """Return sorted list of `(slug, zh_name, en_name, style, [hex; 6])`."""
    out = list(_EXTRA_CREATURES)
    for path in sorted(FAUNA_DATA.glob("*.json")):
        group = path.stem
        for rec in json.loads(path.read_text(encoding="utf-8")):
            hexes = tuple(PALETTE[c] for c in rec["colors"])
            out.append((f"fauna_{rec['key']}", rec["zh"], rec["en"], group, hexes))
    out.sort(key=lambda item: item[0])
    return out


def generate():
    tex_dir = PACK / "textures" / "item"
    icon_dir = PACK / "models" / "icons"
    zh_lines = [
        "ui.creative.tab.spawn_egg = 召唤卵",
        "ui.tips.cat.spawn_egg = 召唤卵",
    ]
    en_lines = [
        "ui.creative.tab.spawn_egg = Spawn Eggs",
        "ui.tips.cat.spawn_egg = Spawn Egg",
    ]
    creatures = all_creatures()
    for idx, (slug, zh_name, en_name, style, colors) in enumerate(creatures):
        key = f"spawn_egg_{slug}"
        draw_egg(colors, style, idx).save(tex_dir / f"{key}.png")
        manifest = {"key": f"base:{key}", "texture": f"item/{key}"}
        (icon_dir / f"{key}.json").write_text(
            json.dumps(manifest, indent=2) + "\n", encoding="utf-8", newline="\n"
        )
        zh_lines.append(f"item.{key} = {zh_name}召唤卵")
        en_lines.append(f"item.{key} = {en_name} Spawn Egg")
    for locale, lines in (("zh_cn", zh_lines), ("en_us", en_lines)):
        lang_file = PACK / "lang" / locale / "spawn_eggs.txt"
        lang_file.parent.mkdir(parents=True, exist_ok=True)
        lang_file.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"generated {len(creatures)} spawn egg icons, manifests, and lang entries")


if __name__ == "__main__":
    generate()
