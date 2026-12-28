#!/usr/bin/env python3
"""面板厂区：`python3 -B tools/gen_campus_display.py [输出文件]`。

北边一座特别大的方盒厂房和东边起步用的小车间，都通了电、上了料，自己在做屏幕：
液晶屏和自发光屏两条线在大厂房里同时开工。屋顶密布风机，北面是气体站和冷却塔。
楼面上的横幅大屏、路南的弧形巨幕、成品立体库和办公楼只是造型。两栋厂房另外各导出一张一键图纸。
"""
import sys
from pathlib import Path

from box_list import save
from campus_car_yard import PAVE
from campus_display_halls import HALLS
from campus_display_yard import coolers, fans, gas_yard, giant, ribbon, warehouse
from campus_kit import Site
from campus_water_yard import office

TOOL = "gen_campus_display.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/display.txt"


def main():
    s = Site()
    s.box((-84, 176), 0, (-150, -4), PAVE)
    s.road((-150, 190), (-3, 4)), s.road((-93, -86), (-150, -4)), s.road((66, 73), (-116, -4)), s.road((58, 65), (5, 96))
    halls = [build(s) for build in HALLS]
    for hall in halls:
        hall.export(TOOL)
    shop, big = halls
    fans(s, big)
    ribbon(s, (-68, 58), big.zs[1] + 2, 13, 19)
    for hall in halls:
        hall.check()
    gas_yard(s, -70, -148), coolers(s, 34, -134)
    warehouse(s, (84, 128), (-112, -72))
    giant(s, -8, 62), office(s, 82, 20)
    for x in range(-130, 180, 20):
        s.lamp(x, 7, 8)
    for z in range(-140, -10, 14):
        s.tree(-98, z, 6)
    for x in [*range(-120, -56, 9), *range(118, 186, 9)]:
        s.tree(x, 14, 6)
    for z in range(16, 92, 12):
        s.tree(70, z, 5), s.tree(53, z, 5)
    s.view("overview", (-30, 104, 156), (6, 0, -34), 15.0)
    s.view("aerial", (150, 84, 64), (0, 4, -54), 10.0)
    s.view("screen", (-6, 5, 92), (-9, 15, 24), 16.8)
    s.view("front", (34, 7, 16), (-34, 10, -14), 15.5)
    s.view("hall", (56, 11, -22), (-14, 1, -60), 12.0)
    s.view("coaters", (-10, 8, -92), (-46, 2, -106), 12.0)
    s.view("steppers", (-22, 4, -86), (-52, 3, -91), 12.0)
    s.view("litho_room", (-8, 7, -80), (-40, 4, -90), 12.0)
    s.view("cells", (-12, 7, -60), (-44, 1, -70), 12.0)
    s.view("evaporators", (-16, 9, -33), (-48, 2, -46), 12.0)
    s.view("bonders", (-30, 6, -50), (-54, 1, -58), 12.0)
    s.view("shop", (124, 9, -15), (96, 2, -38), 12.0)
    s.view("roof", (-66, 34, -8), (6, 16, -70), 11.0)
    s.view("gas", (-96, 24, -168), (-10, 6, -126), 9.5)
    s.view("dusk", (50, 30, 104), (-14, 12, -10), 18.0)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    save(out, s.text(TOOL))
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
