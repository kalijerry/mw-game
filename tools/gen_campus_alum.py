#!/usr/bin/env python3
"""铝厂区：`python3 -B tools/gen_campus_alum.py [输出文件]`。

北边一栋大铝厂房和东边起步用的铝车间，都通了电、上了料，自己在出铝板铝杆。
西面的矿石料场和红泥堆场、北面的烟囱、整流站和氧化铝筒仓、冷却塔和办公楼只是造型。
"""
import sys
from pathlib import Path

from box_list import save
from campus_alum_halls import HALLS
from campus_alum_yard import office_block, ore_yard, red_mud, smelter_back
from campus_car_yard import PAVE
from campus_kit import Site

TOOL = "gen_campus_alum.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/alum.txt"


def main():
    s = Site()
    s.box((-70, 138), 0, (-118, -4), PAVE)
    s.road((-140, 150), (-3, 4)), s.road((48, 55), (-118, -4)), s.road((-8, -1), (5, 48))
    halls = [build(s) for build in HALLS]
    for hall in halls:
        hall.check()
    ore_yard(s, -132, -110), red_mud(s, -132, -46), smelter_back(s), office_block(s, 24, 16)
    for x in range(-130, 150, 20):
        s.lamp(x, 7, 8)
    for x in [*range(-130, -20, 9), *range(66, 148, 9)]:
        s.tree(x, 14, 6)
    s.view("overview", (-84, 70, 92), (0, 2, -46), 15.5)
    s.view("aerial", (140, 80, 50), (-20, 0, -52), 10.0)
    s.view("front", (30, 8, 22), (-12, 8, -12), 15.5)
    s.view("potline", (40, 9, -24), (-20, 2, -30), 12.0)
    s.view("shop", (106, 8, -14), (76, 2, -36), 12.0)
    s.view("mud", (-70, 24, 4), (-108, 0, -30), 16.5)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    save(out, s.text(TOOL))
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
