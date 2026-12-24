"""Hand-made part tables of wild animals (the data plan `custom`), in the same units and frame as
`pack_creature_models`: feet at origin, +X right, front faces -Z. Left and
right are mirrored from one row, so each table only spells out one side."""


def _part(name, parent, lo, hi, texture):
    return {"name": name, "parent": parent, "from": list(lo), "to": list(hi), "texture": texture}


def _legs(x0, x1, front, back, rows):
    """Four legs from `(y0, y1, grow, texture)` rows; `front`/`back` are (z0, z1)."""
    out = []
    for leg, sx, (z0, z1) in (("fl", -1, front), ("fr", 1, front), ("bl", -1, back), ("br", 1, back)):
        for k, (y0, y1, grow, texture) in enumerate(rows):
            a, b = sx * (x0 - grow), sx * (x1 + grow)
            out.append(_part(f"leg_{leg}_{k}", f"leg_{leg}", (min(a, b), y0, z0 - grow),
                             (max(a, b), y1, z1 + grow), texture))
    return out


def _pair(name, parent, x0, x1, y, z, texture):
    """The same box on both sides, `x0 < x1` measured outwards from the middle."""
    return [_part(f"{name}_l", parent, (-x1, y[0], z[0]), (-x0, y[1], z[1]), texture),
            _part(f"{name}_r", parent, (x0, y[0], z[0]), (x1, y[1], z[1]), texture)]


def _one(name, parent, half, y, z, texture):
    """A box centred on the middle plane."""
    return [_part(name, parent, (-half, y[0], z[0]), (half, y[1], z[1]), texture)]


# 雪原驼鹿：长腿、短尾白臀、浅色分叉角。
FROSTDEER = (
    _legs(3.5, 7.5, (-13, -9), (9, 13), [(3, 23, 0, "coat"), (0, 3, 0.3, "dark")])
    + _one("body", "body", 8.5, (21, 36), (-16, 14), "coat")
    + _one("belly", "body", 7, (19.5, 21.5), (-12, 10), "under")
    + _one("chest", "body", 6.5, (22, 33), (-17.5, -15.5), "under")
    + _one("rump", "body", 7, (25, 34), (13.5, 14.8), "under")
    + _one("frost", "body", 6, (35.6, 37), (-14, 2), "accent")
    + _one("neck", "head", 4, (31, 47), (-20, -13), "coat")
    + _one("throat", "head", 3, (31, 41), (-21, -19.5), "under")
    + _one("head", "head", 5, (43, 53), (-25, -16), "coat")
    + _one("muzzle", "head", 3, (43, 48), (-31, -24.5), "under")
    + _one("nose", "head", 1.8, (45.5, 48.4), (-31.8, -30.5), "dark")
    + _pair("eye", "head", 2.2, 4.4, (47.5, 50.5), (-25.6, -25), "eye")
    + _pair("glint", "head", 3.2, 4.2, (49.2, 50.3), (-25.8, -25.4), "under")
    + _pair("ear", "head", 5, 10, (49, 53), (-19.5, -17), "coat")
    + _pair("ear_in", "head", 6, 9, (50, 52), (-19.9, -19.4), "accent")
    + _pair("antler_stem", "head", 2.5, 4.5, (52.5, 62), (-20, -18), "trim")
    + _pair("antler_beam", "head", 4.5, 9, (59, 61), (-20, -18), "trim")
    + _pair("antler_tip", "head", 7.5, 9.5, (61, 68), (-20, -18), "trim")
    + _pair("antler_tine", "head", 3, 4.5, (58, 65), (-23, -21), "trim")
    + _pair("antler_brow", "head", 2.8, 4.3, (57, 59), (-22, -19.5), "trim")
    + _one("tail", "tail", 2.5, (29, 35), (13.5, 18), "under")
)

# 野兔：大后腿、长耳、绒球尾。
SANDHARE = (
    _legs(2, 5, (-7, -4), (4, 8), [(0, 7, 0, "coat")])
    + _pair("haunch", "body", 3.5, 7.5, (4, 13), (1, 10), "coat")
    + _pair("foot", "body", 3.5, 6.5, (0, 2), (-1, 9), "under")
    + _one("body", "body", 5.5, (5, 16), (-8, 8), "coat")
    + _one("belly", "body", 4, (4, 5.5), (-6, 5), "under")
    + _one("chest", "body", 3.5, (6, 13), (-9, -7.5), "under")
    + _one("head", "head", 5, (13, 22), (-14, -6), "coat")
    + _one("muzzle", "head", 3, (13.5, 17.5), (-16, -13.5), "under")
    + _one("nose", "head", 1.2, (16.5, 18), (-16.6, -15.8), "accent")
    + _pair("eye", "head", 2, 4.4, (18, 21), (-14.6, -14), "eye")
    + _pair("glint", "head", 3.2, 4.2, (19.8, 20.8), (-14.8, -14.4), "under")
    + _pair("ear", "head", 1.2, 4.4, (21, 34), (-10.5, -8.5), "coat")
    + _pair("ear_in", "head", 2, 3.6, (23, 32), (-10.9, -10.4), "accent")
    + _pair("ear_tip", "head", 1.2, 4.4, (34, 36), (-10.5, -8.5), "dark")
    + _one("tail", "tail", 2.8, (10, 16), (7.5, 12), "under")
)

# 野猪：敦实、长吻、短獠牙、背上一道硬鬃。
BRISTLEBOAR = (
    _legs(5, 10, (-13, -8), (8, 13), [(3, 12, 0, "coat"), (0, 3, 0.3, "dark")])
    + _one("shoulder", "body", 11.5, (10, 31), (-16, -1), "coat")
    + _one("hind", "body", 10, (11, 27), (-1.5, 16), "coat")
    + _one("belly", "body", 8.5, (8.5, 11), (-11, 11), "under")
    + _one("mane_front", "body", 2.5, (30.5, 35), (-16, -2), "dark")
    + _one("mane_back", "body", 2, (26.5, 29.5), (-2, 12), "dark")
    + _pair("bristle", "body", 11.2, 12, (24, 31), (-14, -4), "dark")
    + _one("head", "head", 8, (13, 28), (-26, -15), "coat")
    + _one("snout", "head", 4.5, (13.5, 20.5), (-33, -25.5), "under")
    + _one("disc", "head", 4, (14.5, 20), (-34, -32.5), "accent")
    + _pair("nostril", "head", 1, 2.6, (16.5, 18.5), (-34.4, -33.8), "dark")
    + _pair("tusk", "head", 4.5, 6, (13.5, 19), (-30.5, -28.5), "trim")
    + _pair("eye", "head", 3.5, 6, (22, 24.8), (-26.6, -26), "eye")
    + _pair("glint", "head", 4.8, 5.8, (23.6, 24.6), (-26.8, -26.4), "trim")
    + _pair("ear", "head", 5, 9.5, (27, 33), (-20, -17), "dark")
    + _one("tail", "tail", 1, (16, 25), (15.5, 17.5), "coat")
    + _one("tuft", "tail", 1.8, (13, 17), (15, 18.5), "dark")
)

# 泽鼠：圆桶身、钝头、小耳、短腿，没有尾巴。
MARSHCAVY = (
    _legs(4, 8.5, (-10, -6), (6, 11), [(2, 9, 0, "coat"), (0, 2, 0.3, "dark")])
    + _one("body", "body", 10, (7, 24), (-12, 14), "coat")
    + _one("back", "body", 8.5, (23.5, 25.5), (-8, 11), "accent")
    + _one("belly", "body", 8, (5.5, 7.5), (-9, 11), "under")
    + _one("rump", "body", 8.5, (10, 21), (13.5, 16), "coat")
    + _one("head", "head", 6.5, (16, 29), (-21, -10), "coat")
    + _one("muzzle", "head", 5, (16, 24), (-25, -20.5), "under")
    + _one("nose", "head", 2.5, (21.5, 24.3), (-25.6, -24.5), "dark")
    + _one("mouth", "head", 1, (17.5, 19.5), (-25.4, -24.8), "dark")
    + _pair("eye", "head", 3, 5.4, (24, 26.8), (-21.6, -21), "eye")
    + _pair("glint", "head", 4.2, 5.2, (25.6, 26.6), (-21.8, -21.4), "under")
    + _pair("ear", "head", 4, 7.5, (28.5, 32), (-14, -11.5), "dark")
)

# 名字 -> (趴下下降, 颈轴, 尾轴, 胯高, 前腿 z, 后腿 z, 部件)。
WILD = {
    "snow_elk": (19, (34, -14), (33, 14), 23, -11, 11, FROSTDEER),
    "hare": (3, (14, -7), (13, 8), 7, -5.5, 6, SANDHARE),
    "boar": (8, (21, -16), (25, 16), 12, -10.5, 10.5, BRISTLEBOAR),
    "marsh_cavy": (5.5, (19, -11), (16, 14), 9, -8, 8.5, MARSHCAVY),
}
