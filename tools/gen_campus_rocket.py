#!/usr/bin/env python3
"""火箭厂区：`python3 -B tools/gen_campus_rocket.py [输出文件]`。

西边的探空火箭车间和正中连着高塔的火箭厂房都在造箭；造好的运载火箭从塔东的转运坞由转运车载到一百米外的发射台，
推进剂站灌好的罐顺着管道进台，加满就倒计时、升空。两栋厂房各导出一张一键图纸，推进剂站和场外的塔、罐、楼不导出。
"""
import sys
from pathlib import Path

from box_list import save
from campus_kit import Site
from campus_rocket_halls import HALLS, fuel_hall
from campus_rocket_yard import LINE, PAD, control, crawlerway, farm, garden, pad, stands
from campus_water_yard import office

TOOL = "gen_campus_rocket.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/rocket.txt"


def main():
    s = Site()
    s.box((-142, 52), 0, (-74, -4), "concrete")
    s.road((-150, 206), (-3, 4)), s.road((-96, -89), (-74, -4)), s.road((146, 153), (5, 60))
    halls = [build(s) for build in HALLS]
    for hall in halls:
        hall.export(TOOL)
    fuel = fuel_hall(s)
    crawlerway(s), pad(s), farm(s, fuel), control(s), garden(s), stands(s), office(s, 62, 18)
    # 火箭厂房矮的那半边：屋顶的新风机组。
    for x in range(-66, -8, 16):
        s.box((x, x + 9), (16, 19), (-58, -51), "plant_housing"), s.box((x, x + 9), 18, -51, "dye_blue"), s.box((x + 1, x + 8), 20, (-57, -52), "floor_grate")
    for hall in (*halls, fuel):
        hall.check()
    # 发射台东边是一片水。
    s.box((208, 262), -1, (-140, 70), "sand"), s.box((212, 262), 0, (-140, 70), "water"), s.box((204, 211), 0, (-140, 70), "sand")
    for x in range(-140, 200, 20):
        s.lamp(x, 7, 8)
    for x in range(-146, -96, 9):
        s.tree(x, 14, 6), s.tree(x, 30, 5)
    s.view("overview", (20, 84, 134), (76, 8, -40), 15.0)
    s.view("aerial", (232, 66, 40), (96, 10, -44), 10.0)
    s.view("pad", (134, 8, -8), (PAD - 1, 20, LINE), 16.2)
    s.view("climb", (104, 10, 24), (PAD - 4, 34, LINE), 17.2)
    s.view("tower", (PAD + 20, 24, LINE + 14), (PAD - 2, 18, LINE - 2), 11.0)
    s.view("way", (152, 22, LINE + 15), (70, 10, LINE), 14.0)
    s.view("bay", (43, 5, -15), (22, 17, -40), 12.0)
    s.view("hall", (2, 11, -16), (-46, 1, -46), 12.0)
    s.view("weld", (-34, 9, -40), (-56, 3, -54), 12.0)
    s.view("test", (0, 7, -40), (-18, 4, -54), 12.0)
    s.view("booster", (-20, 7, -14), (-44, 2, -24), 12.0)
    s.view("shop", (-104, 9, -15), (-130, 2, -34), 12.0)
    s.view("control", (104, 5, -11), (96, 2, -24), 12.0)
    s.view("garden", (56, 8, 60), (-10, 14, 20), 16.5)
    s.view("dusk", (92, 22, 34), (PAD - 10, 22, LINE), 18.0)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    s.pad = (PAD, 1, LINE + 7)
    save(out, s.text(TOOL))
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
