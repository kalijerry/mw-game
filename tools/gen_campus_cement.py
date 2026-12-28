#!/usr/bin/env python3
"""水泥厂区：`python3 -B tools/gen_campus_cement.py [输出文件]`。

南边一栋大厂房通了电、备了料，自己在运转，出混凝土。北面的预热塔、斜置长窑、熟料库和成排水泥仓，
西面的原料堆场和料仓只是造型。厂房另外导出一张一键图纸。
"""
import sys
from pathlib import Path

from box_list import save
from campus_car_yard import PAVE
from campus_cement_halls import HALLS
from campus_cement_yard import yard
from campus_kit import Site

TOOL = "gen_campus_cement.py"
OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/cement.txt"


def main():
    s = Site()
    s.box((-112, 122), 0, (-128, -4), PAVE)
    s.road((-130, 130), (-3, 4)), s.road((-52, -45), (-90, -4)), s.road((30, 37), (-90, -4))
    halls = [build(s) for build in HALLS]
    yard(s)
    for x in range(-120, 130, 20):
        s.lamp(x, 7, 8)
    for x in range(-118, -52, 9):
        s.tree(x, 10, 6), s.tree(x + 70, 12, 5)
    for hall in halls:
        hall.check()
        hall.export(TOOL)
    s.view("overview", (-104, 78, 78), (6, 16, -70), 16.4)
    s.view("aerial", (150, 96, 40), (10, 6, -76), 9.5)
    s.view("tower", (-70, 30, -150), (-20, 36, -104), 10.0)
    s.view("kiln", (20, 22, -152), (16, 12, -108), 15.5)
    s.view("silos", (126, 26, 6), (72, 20, -52), 16.8)
    s.view("hall", (14, 10, -20), (-28, 3, -52), 12.0)
    s.view("dusk", (60, 44, 84), (0, 24, -80), 18.3)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    save(out, s.text(TOOL))
    print(out, len(s.cells), len(s.stands), out.stat().st_size)


if __name__ == "__main__":
    main()
