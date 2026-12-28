"""芯片厂区的两栋厂房：能沿参观廊看的大晶圆厂房和锯齿顶封装厂房。两栋都能开工，裸片经一根管直接送过去封装。"""
from campus_clean import FLOOR, LIGHT, WALL, entrance, litho_room
from campus_hall import Hall, pipe, widths

PULL, CLEAN, IMPLANT, COAT = "crystal_puller_t5", "wafer_cleaner_t5", "wafer_implanter_t5", "film_coater_t5"
SAW, STEP, ETCH = ([f"wafer_{k}_t{t}" for t in (5, 6, 7)] for k in ("saw", "stepper", "etcher"))
STAMP, DIE, WIRE, MOLD, TRIM = (f"{k}_t5" for k in ("frame_stamper", "die_bonder", "wire_bonder", "mold_press", "trim_tester"))
FLIP, STACK = "flip_bonder_t6", "stack_bonder_t7"
WIDE = widths("chip", "package", "chip_sort")
# 各种工位的 (宽, 用电)。用电照 plants/silicon.rs、plants/pack.rs：没写明的是 5 档的 100、封装的 60。
CHIP = {b: (WIDE[b], 100) for b in (PULL, IMPLANT)} | {b: (WIDE[b], 50) for b in (CLEAN, COAT)}
MASK, LAYER, WASH = "mask_writer_t5", "layer_etcher_t5", "mask_cleaner_t5"
CHIP |= {MASK: (WIDE[MASK], 100), LAYER: (WIDE[LAYER], 50), WASH: (WIDE[WASH], 50)}
CHIP |= {b: (WIDE[b], n * (5 + i)) for kind, n in ((SAW, 20), (STEP, 20), (ETCH, 10)) for i, b in enumerate(kind)}
PACK = {b: (WIDE[b], 60) for b in (STAMP, DIE, WIRE, MOLD, TRIM)} | {FLIP: (WIDE[FLIP], 120), STACK: (WIDE[STACK], 240)}
# 晶圆厂房：南墙外是参观廊，屋顶以上是风机层。
FAB_X, FAB_Z, CEILING, FAB_H = (-60, 60), (-70, -23), 12, 20
PACK_X, PACK_Z = (76, 130), (-72, 32)
# 屋顶光井的北沿，每道三格宽，躲开风机。
WELLS = (-69, -59, -50, -41, -27)
# 裸片从晶圆厂房东墙到封装厂房西墙走这一排。
CHIPS_Z = -36
# 罐里灌的量够样板连着跑一个多小时。
SUPPLY = 2_000_000
# 光刻要 90、封装要 80：过滤单元的风量（每台 500 格）得盖住整间。
CELLS_PER_FILTER = 480


def lines(hall, groups, left, z, kinds, gap=3):
    """同一排摆几组，组和组之间留一条过道。"""
    for group in groups:
        left = hall.row(group, left, z, kinds) + gap


def shell(s):
    """晶圆厂房的外壳：白墙白顶，顶上一排灯一排墙板；南面整面玻璃朝着参观廊。"""
    s.hall(FAB_X, (FAB_Z[0], -14), FAB_H, wall="marble", accent="vault_prism_block", bay=10, bands=((16, 18),), base="vault_slate_brick",
           column="plant_wall", floor=FLOOR)
    (x0, x1), (z0, z1) = FAB_X, FAB_Z
    for x in FAB_X:
        s.box(x, (1, CEILING), (z0, z1), WALL)
    s.box(FAB_X, (1, CEILING), z0, WALL), s.box(FAB_X, CEILING + 1, (z0, z1), WALL)
    for z in (-65, -61, -54, -45, -36, -31):
        for x in range(x0 + 3, x1 - 5, 8):
            s.box((x, x + 5), CEILING + 1, z, LIGHT)
    # 光井从屋顶穿过风机层，把日光引到过道上。
    for z in WELLS:
        for x in range(x0 + 3, x1 - 5, 8):
            for y in (CEILING + 1, FAB_H + 1):
                s.box((x, x + 5), y, (z, z + 2), "plant_glass")
    s.box(FAB_X, (1, CEILING), z1, WALL)
    for x in range(x0 + 2, x1 - 8, 9):
        s.box((x, x + 7), (2, 11), z1, "plant_glass")


def gallery(s):
    """南墙前两层高的参观廊：外面整面玻璃，隔着玻璃看洁净室。"""
    x0, x1 = FAB_X
    s.box((x0 + 2, x1 - 2), (2, 11), -14, "plant_glass")
    for x in range(x0, x1 + 1, 5):
        s.box(x, (1, 12), -14, "plant_column")
    s.box((x0 + 1, x1 - 1), 12, (-22, -15), "plant_housing"), s.box((x0 + 1, x1 - 1), 0, (-22, -15), "tile_ceramic")
    s.box((x0 + 1, x1 - 1), 11, -18, "vault_panel_lit_bright")
    for x in range(-50, 51, 20):
        s.box((x, x + 3), 1, -16, "dirt"), s.box((x, x + 3), 2, -16, "leaves_citrus")


def fab(s):
    """晶圆厂房：北排拉晶、切片、清洗、注入，中排镀膜和刻蚀，南排正中是黄光间，三代光刻机都有。"""
    shell(s), gallery(s)
    hall = Hall(s, "chip_fab", FAB_X, FAB_Z, CEILING + 1, "plant_terminal_wafer")
    hall.per_fan = 1900
    lines(hall, ([PULL] * 4, [PULL] * 4, SAW, [CLEAN] * 3, [IMPLANT] * 3, [IMPLANT] * 3), -56, -60, CHIP)
    lines(hall, ([COAT] * 4, [COAT] * 4, [IMPLANT] * 3, *([kind] * 3 for kind in ETCH), [MASK] * 2, [LAYER] * 2 + [WASH]), -56, -49, CHIP)
    litho_room(s, (-27, 26), (-45, -28), 8, (-43, -39, -35, -31), ((-27, (-38, -36)), (26, (-38, -36))))
    lines(hall, [[STEP[0]] * 3] * 3, -24, -39, CHIP, 2), lines(hall, [[kind] * 3 for kind in STEP], -24, -31, CHIP, 2)
    for left in (-56, 29):
        lines(hall, [[ETCH[0]] * 3] * 2, left, -33, CHIP, 2)
    hall.feed("west", -66, "polysilicon", 2048), hall.feed("west", -62, "quartz_crucible", 2048)
    hall.feed("west", -58, "mask_blank", 2048)
    for n, fluid in enumerate(("hydrogen", "distilled_water", "oxygen")):
        hall.pour("west", -52 + 4 * n, fluid, SUPPLY)
    s.put(FAB_X[1], 1, CHIPS_Z, "port_item_out")
    entrance(s, -30, FAB_Z[1])
    hall.finish(door=-35, per_filter=CELLS_PER_FILTER, filters="plant_filter_t3", gate=None)
    roof(s)
    return hall


def roof(s):
    """屋顶：风机阵、排气管束；正门是挑出的雨棚和发光标识带。"""
    s.vents((-54, 54), (-64, -38), FAB_H + 2)
    for x in range(-50, 52, 12):
        s.box((x, x + 1), (FAB_H + 2, FAB_H + 11 + (x // 12) % 3 * 2), (-31, -30), "panel")
        s.box((x, x + 1), FAB_H + 8, (-31, -30), "vault_prism_block")
        s.box((x, x + 1), FAB_H + 2, (-38, -32), "panel")
    s.door(-4, -14, 9, 5)
    s.box((-14, 14), 8, (-13, -5), "marble"), s.box((-14, 14), 9, (-13, -5), "plant_roof")
    s.box((-14, 14), 8, -5, "vault_panel_lit_bright")
    for x in (-13, 13):
        s.box(x, (1, 7), -6, "deco_quartz_pillar")


def sawtooth(s):
    """锯齿天窗朝北的屋顶，坡面上再开一道，山墙封到顶。"""
    xs, zs = PACK_X, PACK_Z
    for z in range(zs[0], zs[1] - 7, 8):
        for d in range(8):
            y = 13 + (7 - d) * 5 // 7
            s.box(xs, y, z + d, "plant_glass" if d in (4, 5) else "plant_roof")
            for x in xs:
                s.box(x, (13, y), z + d, "plant_wall")
            s.box((xs[0] + 1, xs[1] - 1), (13, y - 1), z + d, "air")
        s.box((xs[0] + 1, xs[1] - 1), (13, 17), z, "plant_glass")


def packaging(s):
    """封装厂房：六排一样的线从冲框机排到切筋测试机，东半边另有倒装和叠装。"""
    xs, zs = PACK_X, PACK_Z
    s.hall(xs, zs, 12, wall=WALL, accent="dye_orange", bay=8, bands=((3, 6),), parapet=0, floor=FLOOR)
    sawtooth(s)
    s.box((80, 126), (2, 10), zs[1], "plant_glass")
    for x in range(80, 127, 6):
        s.box(x, (2, 11), zs[1], "plant_column")
    s.trusses(xs, zs, 12, step=9, depth=1)
    hall = Hall(s, "pack_campus", xs, zs, 18, "plant_terminal_pack")
    whole = [STAMP, DIE, DIE, WIRE, WIRE, WIRE, MOLD, TRIM]
    for n, more in enumerate(([FLIP] * 3, [FLIP] * 3, [STACK] * 3, [STACK] * 3, [TRIM] * 3, [TRIM] * 3)):
        lines(hall, (whole, [STAMP, *more]), 79, -60 + 16 * n, PACK, 3)
        for x in range(81, 124, 8):
            s.box((x, x + 5), 11, -57 + 16 * n, LIGHT)
    for n, (item, count) in enumerate((("copper_plate", 2048), ("copper_plate", 2048), ("wire", 2048), ("sand", 2048))):
        hall.feed("east", -62 + 4 * n, item, count)
    hall.pour("east", -38, "molten_tin", SUPPLY), hall.pour("east", -34, "naphtha", SUPPLY)
    hall.ship("east", 20)
    pipe(s, [(FAB_X[1], 1, CHIPS_Z), (xs[0], 1, CHIPS_Z)])
    entrance(s, 118, zs[1])
    hall.finish(door=100, per_filter=CELLS_PER_FILTER, filters="plant_filter_t2")
    # 空中连廊给人走。
    s.gallery((61, 16, -52), (75, 16, -52), "marble", "plant_glass", w=6, h=5, leg=0)
    return hall


HALLS = (fab, packaging)
