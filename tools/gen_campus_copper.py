#!/usr/bin/env python3
"""铜厂区：`python3 -B tools/gen_campus_copper.py [输出文件]`。

北边一栋大铜厂房和东边起步用的铜车间，都通了电、上了料，自己在出铜线、铜板、铜箔和铜排。
西面的铜矿料场和渣场、北面的烟囱、硫酸罐和阴极铜垛、办公楼只是造型。
"""
import sys
from pathlib import Path

from box_list import save
from campus_alum_yard import office_block, ore_yard
from campus_copper_halls import HALLS
from campus_copper_yard import slag_dump, smelter_back
from campus_car_yard import PAVE
from campus_kit import Site

TOOL = "gen_campus_copper.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/copper.txt"


def main():
    s = Site()
    s.box((-70, 138), 0, (-124, -4), PAVE)
    s.road((-140, 150), (-3, 4)), s.road((48, 55), (-124, -4)), s.road((-8, -1), (5, 48))
    halls = [build(s) for build in HALLS]
    for hall in halls:
        hall.check()
    ore_yard(s, -132, -112, "cooled_basalt"), slag_dump(s, -132, -46), smelter_back(s), office_block(s, 24, 16)
    for x in range(-130, 150, 20):
        s.lamp(x, 7, 8)
    for x in [*range(-130, -20, 9), *range(66, 148, 9)]:
        s.tree(x, 14, 6)
    s.view("overview", (-84, 74, 100), (0, 2, -54), 15.5)
    s.view("aerial", (150, 86, 44), (-20, 0, -62), 10.0)
    s.view("front", (30, 8, 22), (-12, 8, -12), 15.5)
    s.view("cells", (40, 11, -30), (-18, 1, -52), 12.0)
    s.view("furnaces", (40, 10, -56), (-24, 3, -80), 12.0)
    s.view("shop", (110, 9, -14), (76, 2, -44), 12.0)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    save(out, s.text(TOOL))
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
