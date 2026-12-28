#!/usr/bin/env python3
"""玻璃厂区：`python3 -B tools/gen_campus_glass.py [输出文件]`。

北边一栋浮法线大厂房和东边起步用的小窑车间，都通了电、上了料，自己在出玻璃和基板玻璃。
西面的料堆和成品玻璃堆场、北面的烟囱和筒仓、办公楼只是造型。
"""
import sys
from pathlib import Path

from box_list import save
from campus_alum_yard import office_block
from campus_glass_halls import HALLS
from campus_glass_yard import furnace_back, heaps, rack_yard
from campus_car_yard import PAVE
from campus_kit import Site

TOOL = "gen_campus_glass.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/glass.txt"


def main():
    s = Site()
    s.box((-70, 138), 0, (-118, -4), PAVE)
    s.road((-140, 150), (-3, 4)), s.road((48, 55), (-118, -4)), s.road((-8, -1), (5, 48))
    halls = [build(s) for build in HALLS]
    for hall in halls:
        hall.check()
    heaps(s, -132, -110), rack_yard(s, -112, -40), furnace_back(s), office_block(s, 24, 16)
    for x in range(-130, 150, 20):
        s.lamp(x, 7, 8)
    for x in [*range(-130, -20, 9), *range(66, 148, 9)]:
        s.tree(x, 14, 6)
    s.view("overview", (-84, 70, 92), (0, 2, -46), 15.5)
    s.view("aerial", (140, 80, 50), (-20, 0, -52), 10.0)
    s.view("front", (30, 8, 22), (-12, 8, -12), 15.5)
    s.view("line", (40, 11, -22), (-18, 1, -50), 12.0)
    s.view("shop", (94, 8, -12), (74, 2, -30), 12.0)
    s.view("racks", (-60, 14, -2), (-94, 2, -28), 16.5)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    save(out, s.text(TOOL))
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
