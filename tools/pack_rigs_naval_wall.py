"""Four test walls of the same plate, laid level or on end, riveted or welded, whole and shot.

What a hit does follows the way the plates were laid: a riveted wall unzips along its seam and loses
rivets, a welded one splits through the plate along its grain. Samples only (no `BLOCKS`)."""
import random
from functools import partial

import rig_art
from pack_rig_kit import box, group, rig
from pack_rigs_naval import tile

COLS, ROWS = 6, 4


def panel(kind, way, hurt):
    """A wall of two-block plates, 6 wide and 4 high, on a frame."""
    rnd = random.Random(len(kind) * 7 + len(way))
    out = [box(x, 0, 8, x + 5, ROWS * 16, 14, "steel_rivet") for x in (2, 45.5, 89)] + [box(0, 0, 4, 96, 3, 18, "graphite")]
    level = way == "h"
    long_cells, short_cells = (COLS, ROWS) if level else (ROWS, COLS)
    for s in range(short_cells):
        shift = s % 2
        for c in range(long_cells):
            col, row = (c, s) if level else (s, c)
            x0, y0 = col * 16, row * 16
            half = "ab"[(c + shift) % 2]
            dx, dy = x0 + 8 - 52, y0 + 8 - 34
            d = (dx * dx + dy * dy) ** .5
            mark, z, turn = None, 0, None
            if hurt:
                seam_row = s == (2 if level else 3)
                if kind == "riv" and seam_row and abs(c - (2.5 if level else 1.5)) < 2.4:
                    # the lap lets go: this strake lifts off the one below along the whole seam
                    mark = "pop"
                    turn = ("x", 20, (x0, y0 + 16, 0)) if level else ("y", -20, (x0 + 16, y0, 0))
                elif kind == "weld" and seam_row and abs(c - (2.5 if level else 1.5)) < 2.4:
                    mark, z = "crack", 1
                elif d < 13:
                    mark, z = "dent", 3.5
                elif d < 27:
                    mark = ("pop" if kind == "riv" else "scorch") if rnd.random() < .6 else "dent"
                    z = rnd.uniform(0, 1.6)
            out.append(box(x0, y0, z, x0 + 16, y0 + 16, z + 4, tile("turret", kind, way, half, mark), turn=turn))
            if kind == "riv" and mark != "pop":
                # 北面朝外时，图上的右、下分别是模型的 -X、-Y。对齐 2×2 铆钉中心。
                for k in (3, 8, 13):
                    for edge in (3, 12):
                        u, v = (k, edge) if level else (16 - edge, k)
                        px, py = x0 + 16 - u, y0 + 16 - v
                        out.append(box(px - .8, py - .8, z - .8, px + .8, py + .8, z, "steel"))
    if hurt:
        out.append(box(20, 8, 5, 80, 56, 8, "nv_inside"))
        out += [box(x, 0, z, x + 2, 1.6, z + 2, "bright") for x, z in ((rnd.uniform(16, 80), rnd.uniform(-22, -4)) for _ in range(26 if kind == "riv" else 8))]
    # room in front for what has been shot off
    out = [dict(s, box=[v + 24 * (i % 3 == 2) for i, v in enumerate(s["box"])], **({"turn": dict(s["turn"], pivot=[*s["turn"]["pivot"][:2], s["turn"]["pivot"][2] + 24])} if "turn" in s else {})) for s in out]
    return rig((COLS, ROWS, 3), group(out))


RIGS = {f"naval_wall_{k}_{w}{'_hit' if h else ''}": (lambda k=k, w=w, h=h: panel(k, w, h))
        for k in ("riv", "weld") for w in ("h", "v") for h in (False, True)}

# 单板只有工程稿。作为拼装件随主题读取，不登记方块，也不随默认材质包分发。
PLATES = ("riv_h", "riv_v", "weld_h", "weld_v")
for joint in PLATES:
    for suffix in ("", "_hit"):
        name = f"naval_plate_{joint}{suffix}"
        RIGS[name] = partial(rig_art.load, rig_art.ART / "ships" / f"{name}.bbmodel")
