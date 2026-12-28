"""造型实体的外框，转过角度的也算。"""
import math


def swung(turn, p, back=False):
    """Point `p` carried round the solid's own turn, or back again."""
    a = math.radians(-turn["deg"] if back else turn["deg"])
    i = "xyz".index(turn["axis"])
    j, k = (i + 1) % 3, (i + 2) % 3
    out, c = list(p), turn["pivot"]
    u, v = p[j] - c[j], p[k] - c[k]
    out[j], out[k] = c[j] + u * math.cos(a) - v * math.sin(a), c[k] + u * math.sin(a) + v * math.cos(a)
    return out


def extent(solid):
    if "turn" in solid:
        lo, hi = extent({k: v for k, v in solid.items() if k != "turn"})
        ends = [swung(solid["turn"], [(lo, hi)[n >> k & 1][k] for k in range(3)]) for n in range(8)]
        return [min(p[k] for p in ends) for k in range(3)], [max(p[k] for p in ends) for k in range(3)]
    if "box" in solid:
        return solid["box"][:3], solid["box"][3:]
    d = solid["drum"]
    i = "xyz".index(d["axis"])
    r = d["radius"]
    wide = {(i + n) % 3: r * s for n, s in zip((1, 2), d.get("stretch", (1, 1)))}
    return [d["span"][0] if k == i else d["at"][k] - wide[k] for k in range(3)], [d["span"][1] if k == i else d["at"][k] + wide[k] for k in range(3)]
