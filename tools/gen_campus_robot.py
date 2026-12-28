#!/usr/bin/env python3
"""机器人厂区：`python3 -B tools/gen_campus_robot.py [输出文件]`。

西边是两条工艺都有的机器人厂房，东边是只出搬运机的起步车间，都通了电、上了料，自己在做机器人。
路南的指挥亭里有真的指挥台和工程仓：把下线的机器人放进工程仓，就能在练习场上派活。两栋厂房另外各导出一张一键图纸。
"""
import sys
from pathlib import Path

from box_list import save
from campus_car_yard import PAVE
from campus_kit import Site
from campus_robot_halls import HALLS
from campus_robot_yard import docks, ground, pavilion, rooftop, statue
from campus_water_yard import office

TOOL = "gen_campus_robot.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/robot.txt"


def main():
    s = Site()
    s.box((-86, 76), 0, (-88, -4), PAVE), s.box((-86, 76), 0, (5, 68), "grass")
    s.road((-110, 100), (-3, 4))
    halls = [build(s) for build in HALLS]
    for hall in halls:
        hall.export(TOOL)
        rooftop(s, hall)
        hall.check()
    pavilion(s, 12, 14), ground(s, (-44, 12), (24, 60))
    docks(s, -76, 16, 3), statue(s, 36, 18), office(s, 36, 40)
    for x in range(-100, 100, 20):
        s.lamp(x, 7, 8)
    for x in (*range(-80, -46, 8), *range(24, 72, 8)):
        s.tree(x, 64, 5)
    for z in range(30, 60, 9):
        s.tree(-52, z, 5), s.tree(22, z, 5)
    for z in range(-80, -10, 12):
        s.tree(68, z, 6)
    s.view("overview", (30, 66, 100), (-14, 0, -20), 15.0)
    s.view("aerial", (-120, 60, 40), (-20, 4, -40), 10.0)
    s.view("front", (-4, 7, 14), (-44, 6, -20), 15.5)
    s.view("parts", (-24, 9, -62), (-56, 1, -74), 12.0)
    s.view("print", (1, 9, -60), (-28, 1, -74), 12.0)
    s.view("joints", (-34, 7, -50), (-58, 2, -60), 12.0)
    s.view("assembly", (-44, 6, -36), (-60, 2, -46), 12.0)
    s.view("builders", (-6, 9, -31), (-34, 3, -46), 12.0)
    s.view("test", (0, 9, -15), (-40, 3, -30), 12.0)
    s.view("shop", (57, 9, -15), (34, 2, -36), 12.0)
    s.view("yard", (18, 14, 66), (-14, 2, 20), 16.0)
    s.view("statue", (44, 6, 38), (36, 14, 18), 16.5)
    s.view("dusk", (60, 26, 70), (-10, 8, -14), 18.1)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    save(out, s.text(TOOL))
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
