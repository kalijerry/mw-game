"""16x16 RGBA item icons for the 15 base mainline items."""
import math

from pack_iso import iso_cube
from pack_mainline import CRYSTAL, EMBER, GOLD, IRON, SANCTUM, VOID, WOOD
from pack_palette import TILE, new_tile


def _gem(ramp_c, rows):
    img = new_tile()
    for y, x0, x1 in rows:
        for x in range(x0, x1 + 1):
            t = 4 if x == x0 + 1 and y < 8 else 3 if x < 8 else 1 if x == x1 else 2
            img.putpixel((x, y), ramp_c[t])
    return img


def _pick_icon():
    img = new_tile()
    for i in range(2, 14):
        img.putpixel((i, 15 - i), WOOD[3])
    for k in range(-4, 5):
        x, y = 8 + k, 3 + abs(k) // 2 + (2 if abs(k) > 2 else 0)
        img.putpixel((x, y), CRYSTAL[4 if k < 0 else 3])
        img.putpixel((x, y + 1), CRYSTAL[1])
    return img


def _sword_icon():
    img = new_tile()
    for i in range(4, 13):
        x, y = i + 1, 14 - i
        img.putpixel((x, y), CRYSTAL[4])
        if x < 15:
            img.putpixel((x + 1, y), CRYSTAL[2])
        if y < 15:
            img.putpixel((x, y + 1), CRYSTAL[1])
    for dx, dy in ((3, 9), (4, 10), (5, 11), (6, 12)):
        img.putpixel((dx, dy), IRON[3])
    for x, y in ((3, 12), (2, 13)):
        img.putpixel((x, y), WOOD[2])
    img.putpixel((1, 14), CRYSTAL[3])
    return img


def _armor_icon(mask):
    img = new_tile()
    for y, row in enumerate(mask):
        for x, ch in enumerate(row):
            if ch != ".":
                idx = {"d": 0, "m": 2, "h": 4, "b": 3}[ch]
                img.putpixel((x, y), CRYSTAL[idx])
    return img


def _dust_icon(ramp_c):
    img = new_tile()
    for y in range(7, 13):
        for x in range(3 + (12 - y) // 2, 13 - (12 - y) // 2):
            tone = 4 if (x * 3 + y) % 5 == 0 else 3 if y < 10 else 2
            img.putpixel((x, y), ramp_c[tone])
    for x in range(4, 12):
        img.putpixel((x, 13), ramp_c[0])
    return img


def _igniter_icon():
    img = new_tile()
    for y in range(4, 13):
        img.putpixel((4, y), IRON[2])
        img.putpixel((5, y), IRON[3])
    for x in range(4, 12):
        img.putpixel((x, 12), IRON[1])
        img.putpixel((x, 4), IRON[3])
    for x, y, t in ((9, 6, 4), (10, 6, 3), (8, 7, 3), (9, 7, 4), (10, 7, 2), (9, 8, 2), (10, 8, 1)):
        img.putpixel((x, y), EMBER[t])
    return img


def _locator_icon():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            d = math.hypot(x - 7.5, y - 7.5)
            if 4.6 <= d <= 6.2:
                img.putpixel((x, y), SANCTUM[4 if y < 7 else 2])
            elif d < 4.6:
                img.putpixel((x, y), CRYSTAL[4 if d < 1.8 else 1 if y > 8 else 2])
    img.putpixel((7, 1), GOLD[3])
    img.putpixel((8, 1), GOLD[4])
    return img


def _key_icon():
    img = new_tile()
    for y in range(2, 7):
        for x in range(5, 11):
            d = abs(x - 7.5) + abs(y - 4.0)
            if 1.4 <= d <= 3.0:
                img.putpixel((x, y), VOID[4 if y < 4 else 2])
    for y in range(6, 14):
        img.putpixel((7, y), CRYSTAL[3])
        img.putpixel((8, y), VOID[3])
    for x, y in ((9, 10), (10, 10), (9, 12), (10, 12), (11, 12)):
        img.putpixel((x, y), CRYSTAL[4 if x == 9 else 2])
    return img


def _trophy_icon():
    img = new_tile()
    for y in range(TILE):
        for x in range(TILE):
            ax, ay = abs(x - 7.5), abs(y - 7.5)
            if ax + ay <= 4.5 or (ax <= 1.2 and ay <= 6.5) or (ay <= 1.2 and ax <= 6.5):
                tone = 4 if ax + ay < 2.2 else 3 if y < 8 else 2
                img.putpixel((x, y), GOLD[tone])
    for x in range(5, 11):
        img.putpixel((x, 13), VOID[3])
    return img


def _gate_icon():
    """砖框里一片紫色门面。"""
    img = new_tile()
    for y in range(1, 15):
        for x in range(3, 13):
            if x in (3, 4, 11, 12) or y in (1, 2, 14):
                img.putpixel((x, y), GOLD[3 if y < 8 else 2])
            else:
                img.putpixel((x, y), VOID[4 if abs(x - 7.5) < 1.5 and abs(y - 8) < 3 else 2])
    return img


def mainline_icons(tiles):
    """16x16 RGBA item icons for all 15 base mainline items."""
    helmet = [
        "................", "................", "................", ".....hhhhhh.....",
        "....hmmmmmmh....", "...hmb....bmh...", "...hm......mh...", "...hm......mh...",
        "...hd......dh...", "................", "................", "................",
        "................", "................", "................", "................",
    ]
    chest = [
        "................", "................", "..hhh......hhh..", ".hmmmh....hmmmh.",
        ".hmmmmhhhhmmmmh.", ".hmdmmmmmmmmmdh.", "..hdmmhbbhmmdh..", "...hmmmmmmmmh...",
        "...hmmdbbdmhh...", "...hmmmmmmmmh...", "...hmddddddmh...", "....hhhhhhhh....",
        "................", "................", "................", "................",
    ]
    legs = [
        "................", "................", "...hhhhhhhhhh...", "...hmmmmmmmmh...",
        "...hmmdbbdmhh...", "...hmmm..mmmh...", "...hmmd..dmmh...", "...hmmh..hmmh...",
        "...hmmh..hmmh...", "...hmmd..dmmh...", "...hmmd..dmmh...", "...hddd..dddh...",
        "................", "................", "................", "................",
    ]
    boots = [
        "................", "................", "................", "................",
        "................", "................", "..hhhh....hhhh..", "..hmmh....hmmh..",
        "..hmmh....hmmh..", ".hmbmh....hmbmh.", ".hdddhh..hhdddh.", ".hhhhhh..hhhhhh.",
        "................", "................", "................", "................",
    ]
    return {
        "deep_crystal": _gem(CRYSTAL, ((2, 7, 8), (3, 6, 9), (4, 5, 10), (5, 4, 11), (6, 4, 11), (7, 4, 11), (8, 4, 11), (9, 5, 10), (10, 6, 9), (11, 6, 9), (12, 7, 8))),
        "crystal_pick": _pick_icon(),
        "crystal_sword": _sword_icon(),
        "crystal_helmet": _armor_icon(helmet),
        "crystal_chestplate": _armor_icon(chest),
        "echo_chestplate": _armor_icon(chest),
        "crystal_leggings": _armor_icon(legs),
        "crystal_boots": _armor_icon(boots),
        "rift_stone": iso_cube(tiles["rift_stone"], tiles["rift_stone"]),
        "rift_igniter": _igniter_icon(),
        "cinder_shard": _gem(EMBER, ((3, 8, 9), (4, 7, 10), (5, 6, 10), (6, 5, 11), (7, 5, 11), (8, 6, 10), (9, 6, 9), (10, 7, 9), (11, 7, 8), (12, 8, 8))),
        "rift_dust": _dust_icon(VOID),
        "sanctum_locator": _locator_icon(),
        "sanctum_key": _key_icon(),
        "sanctum_trophy": _trophy_icon(),
        "sanctum_gate": _gate_icon(),
    }
