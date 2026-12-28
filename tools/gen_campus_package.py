#!/usr/bin/env python3
"""封装厂区：`python3 -B tools/gen_campus_package.py [输出文件]`。

从空中看是一块电路板：正中的塑封测试车间是一颗四边出脚的黑色大芯片，西北冲引线框，东边贴片键合，北边先进封装，
草地里嵌着铜走线，罐区像电容，仓库像电阻，办公楼像晶振，路边的装卸场是一排金手指。
四栋车间通了电、上了料，铜板和裸片进去，封装好的芯片出来；四栋另外各导出一张一键图纸。
"""
import sys
from pathlib import Path

from box_list import save
from campus_kit import Site
from campus_package_halls import HALLS, links
from campus_package_yard import BOARD, capacitors, crystal, fingers, resistor, silkscreen, small_parts, substation, traces

TOOL = "gen_campus_package.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/package.txt"


def main():
    s = Site()
    s.box(BOARD[0], 0, BOARD[1], "grass")
    s.road((-140, 152), (-3, 4))
    traces(s)
    halls = [build(s) for build in HALLS]
    links(s)
    for hall in halls:
        hall.export(TOOL)
    capacitors(s, -116, -66)
    resistor(s, -112, -28, ("brick", BLACK, "dye_orange", "dye_yellow")), resistor(s, -112, -11, ("dye_yellow", "dye_red", BLACK, "dye_yellow"))
    crystal(s, 66, 28), substation(s, 60, -158), fingers(s, (-104, 44), 44)
    small_parts(s), silkscreen(s, halls)
    for x in range(-130, 150, 20):
        s.lamp(x, 7, 8)
    for x in (*range(-110, -34, 9), *range(54, 134, 9)):
        s.tree(x, 14, 5)
    for z in range(-148, -20, 12):
        s.tree(136, z, 6), s.tree(-125, z, 6)
    for hall in halls:
        hall.check()
    s.view("overview", (-70, 92, 84), (0, 0, -50), 15.4)
    s.view("aerial", (128, 104, 40), (0, 0, -64), 10.0)
    s.view("front", (26, 7, 16), (-14, 8, -20), 15.6)
    s.view("pins", (-46, 5, -10), (-30, 8, -60), 15.8)
    s.view("frames", (-76, 8, -90), (-100, 2, -110), 12.0)
    s.view("bonders", (120, 8, -46), (84, 2, -72), 12.0)
    s.view("line", (112, 5, -66), (72, 2, -76), 12.0)
    s.view("molding", (28, 9, -46), (-10, 2, -66), 12.0)
    s.view("trays", (28, 7, -23), (-10, 2, -40), 12.0)
    s.view("stacking", (30, 8, -116), (-10, 2, -136), 12.0)
    s.view("yard", (-54, 20, 10), (-100, 6, -40), 16.2)
    s.view("dusk", (70, 60, 56), (-10, 4, -50), 18.2)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    save(out, s.text(TOOL))
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


BLACK = "cooled_basalt"

if __name__ == "__main__":
    main()
