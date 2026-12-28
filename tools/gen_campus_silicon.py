#!/usr/bin/env python3
"""芯片厂区：`python3 -B tools/gen_campus_silicon.py [输出文件]`。

北边一座能沿参观廊看进去的大晶圆厂房，东边锯齿顶封装厂，两栋都在开工，沙进去、成品芯片出来；中间隔着水院；
西边是拉晶塔、纯水站和气罐区，管廊把它们连起来。
"""
import sys
from pathlib import Path

from box_list import save
from campus_chip_halls import HALLS
from campus_kit import Site

OUT = Path(__file__).resolve().parent.parent / "client/showcase/data/campus/silicon.txt"


def ground(s):
    s.box((-124, 150), 0, (-92, 86), "grass")
    s.box((-66, 132), 0, (-78, -8), "vault_slate_tile")
    s.road((-124, 150), (52, 60))
    s.road((-124, 150), (-88, -82))
    s.road((-76, -70), (-81, 51))
    s.road((138, 144), (-81, 51))
    for x in range(-116, 148, 16):
        s.lamp(x, 50), s.lamp(x, 62)
    for i, x in enumerate(range(-112, 146, 11)):
        s.tree(x, 68 + i % 3 * 2, 5 + i % 2, ("leaves_maple", "leaves_golden", "leaves_birch")[i % 3], "log_birch")


def crystal_tower(s):
    """拉晶塔：一条通高玻璃缝里看得见发光的晶棒。"""
    x, z = -100, -40
    s.hall((x - 9, x + 9), (z - 9, z + 9), 44, wall="marble", accent="vault_prism_block", bay=6, bands=(), column="plant_wall")
    s.box((x - 2, x + 2), (2, 42), z + 9, "plant_glass")
    s.box((x - 2, x + 2), (2, 42), z - 9, "plant_glass")
    s.box((x - 1, x + 1), (4, 34), (z - 1, z + 1), "deco_crystal_block")
    s.box((x - 2, x + 2), (1, 4), (z - 2, z + 2), "smelter_chamber_lit")
    s.box((x - 2, x + 2), (35, 38), (z - 2, z + 2), "metal_block")
    for y in range(6, 42, 7):
        s.ring(x, z, 6, y, "catwalk_steel", 2)
        s.ring(x, z, 8, y + 5, "vault_panel_lit_bright")
    s.box((x - 5, x + 5), (45, 50), (z - 5, z + 5), "plant_wall")
    s.box((x - 5, x + 5), 48, (z - 5, z + 5), "vault_prism_block")
    s.box(x, (51, 60), z, "fence_steel"), s.put(x, 61, z, "vault_line_light_red")


def utilities(s):
    # 纯水站：四座圆池加泵房。
    for i, (cx, cz) in enumerate(((-112, 4), (-94, 4), (-112, 24), (-94, 24))):
        s.disc(cx, cz, 7, (0, 3), "concrete"), s.disc(cx, cz, 6, (1, 3), "water")
        s.box((cx - 7, cx + 7), 4, cz, "catwalk_steel"), s.box(cx, (2, 5), cz, "metal_block")
    # 气罐区：竖罐与球罐，颜色分气体。
    for i, color in enumerate(("vault_prism_block", "dye_orange", "dye_blue", "dye_yellow")):
        s.tank(-116 + i * 9, -68, 3, 16, "marble", color)
    for i, color in enumerate(("vault_prism_block", "dye_orange")):
        cx = -114 + i * 16
        for dx, dz in ((-5, -5), (5, -5), (-5, 5), (5, 5)):
            s.box(cx + dx, (1, 8), -16 + dz, "plant_column")
        s.sphere(cx, 10, -16, 6, "marble", color)
    s.pipe_rack((-84, -68), (-84, 30), 7, ["vault_prism_block", "panel", "copper_block", "dye_blue", "panel", "dye_yellow"])
    for z in (-60, -30, 4):
        s.pipe_rack((-104, z), (-61, z), 7, ["vault_prism_block", "panel", "copper_block", "dye_blue"])


def court(s):
    """水院与办公楼。"""
    s.box((-58, 60), 0, (-4, 44), "vault_slate_tile")
    s.box((-46, 46), 0, (2, 26), "deco_quartz_block"), s.box((-45, 45), 0, (3, 25), "water")
    s.box((-46, 46), -1, (2, 26), "vault_prism_block")
    s.box((-4, 4), 0, (0, 28), "marble")
    for x in range(-40, 42, 16):
        s.put(x, 0, 14, "vault_crystal_lamp")
    # 池中一枚立着的晶圆：细格纹圆盘。
    for i in range(-9, 10):
        for j in range(-9, 10):
            if i * i + j * j <= 84 and j > -9:
                grid = i % 3 == 0 or j % 3 == 0
                rim = i * i + j * j > 66
                s.put(-26 + i, 11 + j, 14, "metal_block" if rim else "vault_prism_block" if grid else "deco_crystal_block")
    s.box((-29, -23), (0, 2), (13, 15), "deco_quartz_chiseled")
    for i, x in enumerate(range(-52, 58, 9)):
        s.tree(x, 36, 5, ("leaves_maple", "leaves_golden")[i % 2], "log_birch")
        s.box((x - 1, x + 1), 0, (35, 37), "grass")


def main():
    s = Site()
    for part in (ground, court, crystal_tower, utilities):
        part(s)
    halls = [build(s) for build in HALLS]
    for hall in halls:
        hall.check()
    halls[0].export("gen_campus_silicon.py")
    s.view("overview", (-112, 50, 84), (24, 0, -26), 15.8)
    s.view("court", (34, 5, 29), (-20, 13, -16), 17.2)
    s.view("gallery", (-52, 4, -18), (20, 5, -27), 11.0)
    s.view("clean", (56, 10, -47), (-10, 2, -58), 11.0)
    s.view("litho", (24, 4, -37), (-10, 3, -36), 11.0)
    s.view("litho_out", (34, 8, -26), (0, 3, -36), 11.0)
    s.view("pullers", (-22, 4, -56), (-52, 5, -62), 11.0)
    s.view("packaging", (127, 9, 29), (96, 3, -20), 11.0)
    s.view("bonders", (112, 5, -37), (88, 2, -46), 11.0)
    s.view("tower", (-78, 16, 0), (-101, 27, -40), 18.3)
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.parent.mkdir(parents=True, exist_ok=True)
    save(out, s.text("gen_campus_silicon.py"))
    print(out, len(s.cells), out.stat().st_size)


if __name__ == "__main__":
    main()
