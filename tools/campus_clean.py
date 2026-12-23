"""洁净室的内装：灯带、光刻间、人走的风淋门。半导体厂和面板厂的厂区脚本用。

外壳还是 `campus_kit.Site.hall` 盖的，这里只往里面添东西；方块见 docs/design/industry-core/content-plants.md 的“洁净室部件”。
"""
FLOOR, WALL, LIGHT = "plant_esd_floor", "cleanroom_wall", "cleanroom_ceiling"
Y_FLOOR, Y_WALL, Y_LIGHT, Y_WINDOW = "yellowroom_floor", "yellowroom_wall", "yellowroom_ceiling", "yellowroom_window"


def strips(s, xs, z, y, roof, light=LIGHT):
    """一排吊着的灯板，正上方的屋顶开一道天窗：洁净厂房要亮。"""
    for x in range(xs[0] + 4, xs[1] - 7, 8):
        s.box((x, x + 3), y, z, light), s.box(x + 1, (y + 1, roof - 1), z, "fence_steel")
        s.box((x, x + 5), roof, (z - 1, z + 2), "glass")


def panes(s, x, y, z, bay=6):
    """一道防紫外窗墙，`x`、`z` 有一个是数、另一个是区间：脚下和顶上各一道墙板，每 `bay` 格一根立柱。"""
    s.box(x, y, z, Y_WINDOW)
    for edge in y:
        s.box(x, edge, z, Y_WALL)
    lo, hi = x if isinstance(x, tuple) else z
    for t in [*range(lo, hi, bay), hi]:
        s.box(*((t, y, z) if isinstance(x, tuple) else (x, y, t)), Y_WALL)


def litho_room(s, xs, zs, top, lamps, gaps):
    """独立的光刻间：四面防紫外窗，黄顶黄地，`top` 是顶板高度，`lamps` 是各排灯的 z。

    `gaps` 是墙上的开口 `(xs, zs)`，人和料从那儿进出，里外的空气也从那儿连着。
    """
    s.box((xs[0] + 1, xs[1] - 1), 0, (zs[0] + 1, zs[1] - 1), Y_FLOOR)
    for z in zs:
        panes(s, xs, (1, top), z)
    for x in xs:
        panes(s, x, (1, top), zs)
    s.box(xs, top, zs, Y_WALL)
    for z in lamps:
        for x in range(xs[0] + 2, xs[1] - 4, 6):
            s.box((x, x + 3), top, z, Y_LIGHT)
    for gx, gz in gaps:
        s.box(gx, (1, 4), gz, "air")


def litho_hood(s, xs, zs, y):
    """机器连成一排、没地方砌墙时用的罩子：黄地板，机器上方垂下三面窗，顶上一片灯。`zs` 从后墙到正面。"""
    s.box(xs, 0, (zs[0], zs[1] + 3), Y_FLOOR)
    panes(s, xs, y, zs[1], bay=4)
    for x in xs:
        panes(s, x, y, zs, bay=8)
    s.box((xs[0] + 1, xs[1] - 1), y[1], (zs[0], zs[1] - 1), Y_WALL)
    for z in range(zs[0] + 1, zs[1], 3):
        s.box((xs[0] + 1, xs[1] - 1), y[1], z, Y_LIGHT)


def entrance(s, x, z):
    """南墙上人走的门：两扇并排的风淋门，边上一盏压差指示灯。"""
    s.box((x - 1, x + 2), (1, 3), z, WALL)
    s.box((x, x + 1), (1, 2), z, "air_shower")
    s.put(x + 2, 2, z, "plant_gauge")
