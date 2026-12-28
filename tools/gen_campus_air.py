#!/usr/bin/env python3
"""飞机厂区：`python3 -B tools/gen_campus_air.py [输出文件]`。

西边两栋拱顶机库从铝板一直做到整架飞机，都通了电、接了料，自己在运转；东边是停机坪、塔台和一条南北向的跑道。
停机坪、小机库和跑道南头的飞机都是真的，坐上去就能开走。两栋厂房另外各导出一张一键图纸。
"""
import sys
from pathlib import Path

from box_list import save
from campus_air_halls import HALLS
from campus_air_yard import apron, fuel, hangars, office, runway, tower
from campus_car_yard import PAVE
from campus_kit import Site

TOOL = "gen_campus_air.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/air.txt"


def main():
    s = Site()
    s.box((-168, 28), 0, (-78, 66), PAVE)
    s.road((-168, 28), (-4, 3))
    runway(s), apron(s)
    halls = [build(s) for build in HALLS]
    for part in (hangars, tower, fuel, office):
        part(s)
    # 两座小机库门前不立灯，飞机要出来。
    for x in (*range(-160, -62, 22), 6, 24):
        s.lamp(x, 6, 9)
    for hall in halls:
        hall.check()
        hall.export(TOOL)
    s.view("overview", (-70, 70, 130), (10, 0, -40), 16.4)
    s.view("aerial", (170, 90, 110), (20, 0, -30), 9.5)
    s.view("front", (34, 14, 26), (-40, 8, -30), 15.5)
    s.view("final", (12, 8, -16), (-50, 4, -30), 12.0)
    s.view("line", (-60, 10, -39), (10, 3, -50), 12.0)
    s.view("wing", (18, 8, -54), (-50, 3, -62), 12.0)
    s.view("shop", (-88, 8, -15), (-140, 4, -34), 12.0)
    s.view("apron", (74, 8, 16), (44, 2, -40), 16.8)
    s.view("runway", (104, 7, 58), (104, 2, -40), 17.2)
    s.view("hangar", (-30, 5, 4), (-20, 4, 34), 10.0)
    s.view("dusk", (130, 34, 90), (30, 10, -30), 18.3)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    save(out, s.text(TOOL))
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
