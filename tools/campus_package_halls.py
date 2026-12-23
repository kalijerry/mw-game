"""封装厂区的四栋车间：引线框冲压、贴片键合、塑封测试、先进封装。

引线框从冲压车间分送贴片键合和先进封装，键合好的再送去塑封测试；各栋都能开工，也各导出一张一键图纸。
外形照芯片的几种封装来：塑封测试是四边出脚的黑色大芯片，贴片键合盖着金色顶盖，先进封装的屋顶叠着三层。
"""
from campus_car_halls import show_windows
from campus_chip_halls import CELLS_PER_FILTER, DIE, FLIP, MOLD, PACK, STACK, STAMP, SUPPLY, TRIM, WIRE, lines
from campus_clean import FLOOR, WALL, entrance, strips
from campus_hall import SIDES, Hall, pipe

BODY, TRAY_BODY, GOLD, SILVER, WHITE = "cooled_basalt", "plant_housing", "dye_yellow", "metal_block", "marble"
TERMINAL = "plant_terminal_pack"
# 塑封测试车间的引脚：每几格一只、一只多宽。
PITCH, WIDE = 6, 3


def clean_box(s, name, xs, zs, h, aisles, accent=GOLD, bands=((8, 9),)):
    """洁净厂房的盒子：白墙板、防静电地板，每条过道上一排灯和一道天窗。"""
    s.hall(xs, zs, h, wall=WALL, accent=accent, bay=8, bands=bands, floor=FLOOR)
    hall = Hall(s, name, xs, zs, h + 1, TERMINAL)
    for z in aisles:
        strips(s, xs, z, h - 2, h + 1)
    return hall


def close(hall, door, way_in):
    """收尾：南墙开卷帘门和风淋门，过滤单元按封装要求的洁净度排密。"""
    entrance(hall.s, way_in, hall.zs[1])
    return hall.finish(door=door, per_filter=CELLS_PER_FILTER, filters="plant_filter_t2")


def lid(s, hall, inset, ys, key):
    """屋顶上盖一块板，给天窗让出一道道缝。"""
    (x0, x1), (z0, z1), roof = hall.xs, hall.zs, hall.top
    for x in range(x0 + inset, x1 - inset + 1):
        for z in range(z0 + inset, z1 - inset + 1):
            if s.cells.get((x, roof, z)) not in ("glass", "plant_exhaust"):
                s.box(x, ys, z, key)


def strip_rolls(s, xs, z):
    """铜带卷：一卷卷立在架子上，等着送进冲框机。"""
    for x in range(xs[0], xs[1] - 4, 6):
        s.box((x, x + 4), 1, (z, z + 2), "plant_truss")
        for i in range(-2, 3):
            for j in range(-2, 3):
                if 1 <= i * i + j * j <= 5:
                    s.box(x + 2 + i, 4 + j, (z, z + 2), "copper_block")


def trays(s, xs, z):
    """料盘架：深灰料盘一层层码着，盘里露出一排金点。"""
    for x in range(xs[0], xs[1] - 3, 6):
        for y in (1, 3, 5):
            s.box((x, x + 3), y, (z, z + 1), TRAY_BODY), s.box((x + 1, x + 2), y + 1, z, GOLD)
        s.box((x, x + 3), 7, (z, z + 1), TRAY_BODY)


def frame_hall(s):
    """冲压车间：三台冲框机把铜板冲成引线框，南窗里立着铜带卷。"""
    xs, zs = (-114, -72), (-122, -84)
    hall = clean_box(s, "pack_frame_hall", xs, zs, 12, (-116, -107, -96, -88), "copper_block")
    show_windows(s, xs, zs[1], (2, 6), 9)
    hall.row([STAMP] * 3, -101, -110, PACK)
    strip_rolls(s, (-108, -78), -95)
    for n in range(4):
        hall.feed("west", -116 + 5 * n, "copper_plate", 2048)
    return close(hall, -94, -82)


def bond_hall(s):
    """贴片键合车间：四排一样的线，一台贴片机带三台键合机；屋顶是一块金色顶盖。"""
    xs, zs = (60, 124), (-122, -28)
    rows = (-108, -91, -74, -57)
    hall = clean_box(s, "pack_bond_hall", xs, zs, 12, [z + d for z in rows for d in (-6, 4)] + [-44, -36])
    show_windows(s, xs, zs[1], (2, 6), 9)
    for z in rows:
        lines(hall, [[DIE, WIRE, WIRE, WIRE]] * 4, 63, z, PACK)
    trays(s, (66, 118), -42)
    goods = ["chip_g2"] * 12 + ["wire"] * 3
    for n, item in enumerate(goods):
        hall.feed("east", -116 + 5 * n, item, 2048)
    hall.pour("east", -38, "molten_tin", SUPPLY)
    close(hall, 88, 104)
    lid(s, hall, 9, 14, WHITE), lid(s, hall, 12, (14, 15), GOLD)
    return hall


def package_hall(s):
    """塑封测试车间：外面整个包着黑壳，四边伸出金色引脚；里面北半边塑封，南半边切筋测试。"""
    xs, zs, h = (-32, 32), (-84, -20), 14
    hall = clean_box(s, "pack_mold_hall", xs, zs, h, (-79, -68, -62, -51, -45, -34, -26), GOLD, ())
    show_windows(s, xs, zs[1], (2, 6), 9)
    lines(hall, [[MOLD] * 3] * 4, -29, -73, PACK), lines(hall, [[MOLD] * 3] * 4, -29, -56, PACK)
    lines(hall, [[TRIM] * 3] * 4, -29, -39, PACK)
    trays(s, (-26, 26), -28)
    casing(s, hall, h)
    pins(s, hall, {("south", x) for x in range(-20, 3)} | {("east", z) for z in range(-64, -55)})
    for n in range(3):
        hall.feed("west", -77 + PITCH * n, "sand", 2048)
    hall.pour("west", -53, "naphtha", SUPPLY)
    hall.ship("west", -35)
    # 门洞穿过外壳。
    s.box((-13, -7), (1, 6), zs[1] + 1, "air"), s.box((-20, -16), (1, 3), zs[1] + 1, "air")
    return close(hall, -12, -19)


def casing(s, hall, h):
    """黑壳：贴着墙外一层，屋顶再一层；天窗和南面的大玻璃露出来，西北角一个亮点标着第一脚。"""
    (x0, x1), (z0, z1) = hall.xs, hall.zs
    for x in (x0 - 1, x1 + 1):
        s.box(x, (1, h + 2), (z0 - 1, z1 + 1), BODY)
    for z in (z0 - 1, z1 + 1):
        s.box((x0 - 1, x1 + 1), (1, h + 2), z, BODY)
    for x in range(x0 + 2, x1 - 7, 9):
        s.box((x, x + 6), (2, 6), z1 + 1, "air")
    for y in (h + 2, h + 3):
        s.box((x0, x1), y, (z0, z1), "air")
    # 刻字的两块不开天窗。
    for mark_zs in ((-61, -53), (-44, -36)):
        for x in range(x0 + 1, x1):
            for z in range(mark_zs[0], mark_zs[1] + 1):
                if s.cells.get((x, h + 1, z)) == "glass":
                    s.put(x, h + 1, z, "plant_roof")
    lid(s, hall, 0, h + 2, BODY)
    for at in (x0, x1):
        s.box(at, h + 2, (z0, z1), BODY)
    s.disc(x0 + 8, z0 + 8, 3, h + 2, "vault_panel_lit_bright")
    mark(s, "MW-G4", -26, -60, h + 2), mark(s, "2612", -10, -43, h + 2)


FONT = {"M": "10001 11011 10101 10101 10001 10001 10001", "W": "10001 10001 10001 10101 10101 11011 10001", "-": "000 000 000 111 000 000 000",
        "G": "01110 10001 10000 10111 10001 10001 01110", "4": "00010 00110 01010 10010 11111 00010 00010", "2": "01110 10001 00001 00110 01000 10000 11111",
        "6": "01110 10000 11110 10001 10001 10001 01110", "1": "010 110 010 010 010 010 111"}


def mark(s, text, x, z, y):
    """激光刻字：白字嵌在黑顶上，一笔两格宽，一格高。"""
    for letter in text:
        rows = FONT[letter].split()
        for j, row in enumerate(rows):
            for i, bit in enumerate(row):
                if bit == "1":
                    s.box((x + 2 * i, x + 2 * i + 1), y, z + j, "deco_quartz_block")
        x += 2 * len(rows[0]) + 2


def pins(s, hall, keep):
    """四边的引脚：从壳里平伸出来，往下折，再平着踩到地上。`keep` 里的位置留给门和管廊。"""
    for side, (axis, _) in SIDES.items():
        lo, hi = hall.zs if axis == 0 else hall.xs
        for a in range(lo + 3, hi - WIDE, PITCH):
            if any((side, p) in keep for p in range(a, a + WIDE)):
                continue
            for p in range(a, a + WIDE):
                for ys, out in (((8, 9), range(2, 5)), ((1, 9), range(5, 6)), ((1, 1), range(6, 10))):
                    for n in out:
                        x, y, z = hall._out(side, p, n, ys[0])
                        s.box(x, (y, ys[1]), z, GOLD)


def advanced_hall(s):
    """先进封装车间：北排倒装，南排叠装；屋顶三层板摞着，像叠起来的芯片。"""
    xs, zs = (-34, 34), (-154, -112)
    hall = clean_box(s, "pack_stack_hall", xs, zs, 12, (-149, -136, -131, -118), "dye_blue")
    show_windows(s, xs, zs[1], (2, 6), 9)
    lines(hall, [[FLIP] * 3] * 4, -31, -141, PACK), lines(hall, [[STACK] * 3] * 4, -31, -124, PACK)
    for n in range(5):
        hall.feed("west", -149 + 5 * n, "chip_g3", 2048)
    hall.pour("west", -122, "molten_tin", SUPPLY)
    for n in range(6):
        hall.feed("east", -149 + 5 * n, "chip_g4", 2048)
    hall.ship("east", -116)
    close(hall, 16, 24)
    for n, key in enumerate(("dye_teal", BODY, "dye_teal")):
        lid(s, hall, 6 + 3 * n, 14 + 3 * n, GOLD), lid(s, hall, 5 + 3 * n, (15 + 3 * n, 16 + 3 * n), key)
    return hall


def links(s):
    """空中管廊：引线框从冲压车间往东直通贴片键合，半路分一支给先进封装；键合好的往西送进塑封测试。"""
    def run(a, b, leg=14):
        s.gallery(a, b, WHITE, "plant_window_band", w=4, h=4, leg=leg)

    run((-71, 7, -103), (59, 7, -103)), run((-10, 7, -111), (-10, 7, -104), 0), run((34, 7, -62), (59, 7, -62), 0)
    # 廊子穿过黑壳，里头那一格也换成管。
    pipe(s, [(-72, 8, -100), (60, 8, -100)])
    pipe(s, [(-72, 8, -102), (-8, 8, -102), (-8, 8, -112)])
    pipe(s, [(60, 8, -60), (32, 8, -60)])


HALLS = (frame_hall, bond_hall, advanced_hall, package_hall)
