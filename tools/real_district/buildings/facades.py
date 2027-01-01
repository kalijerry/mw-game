"""在临近路口的外墙上排布原创色带、店招和点状照明。"""
from itertools import groupby
from zlib import crc32

RADIUS = 92
PALETTES = (
    ("blue", "white", "yellow"),
    ("red", "white", "blue"),
    ("yellow", "black", "white"),
    ("white", "blue", "red"),
)
COVER = {"air", "glass", "light"}


def candidates(plots):
    nearby = []
    for building, cells in plots:
        if len(cells) < 48:
            continue
        x, z = min(cells, key=lambda c: (c[0] ** 2 + c[1] ** 2, c))
        distance = x * x + z * z
        if distance <= RADIUS ** 2:
            nearby.append((distance, building["id"]))
    return {key for _, key in sorted(nearby)[:18]}


def _frontage(world, claimed, faces, opening):
    rows = {}
    for (x, z), normals in faces.items():
        if (x, z) in opening or x * x + z * z > RADIUS ** 2:
            continue
        for dx, dz in normals:
            for distance in range(1, 15):
                cell = x + dx * distance, z + dz * distance
                if cell in claimed:
                    break
                if cell in world.roads:
                    tangent = z if dx else x
                    band = rows.setdefault((dx, dz), {}).setdefault(tangent, [])
                    band.append((x * x + z * z, distance, x, z))
                    break
    choices = []
    for (dx, dz), row in rows.items():
        for _, part in groupby(enumerate(sorted(row)), key=lambda i: i[1] - i[0]):
            run = [min(row[tangent])[2:] for _, tangent in part]
            # 阶梯状斜墙也可布置，对外明显断开的部分分别处理。
            segment = []
            for cell in run:
                if segment and abs(cell[0] - segment[-1][0]) + abs(cell[1] - segment[-1][1]) > 3:
                    if len(segment) >= 5:
                        choices.append((segment, dx, dz))
                    segment = []
                segment.append(cell)
            if len(segment) >= 5:
                choices.append((segment, dx, dz))
    if not choices:
        return []
    def visibility(choice):
        run, dx, dz = choice
        distance = min(x * x + z * z + 4 * max(0, x * dx + z * dz) ** 2 for x, z in run)
        return distance, -len(run), run

    run, _, _ = min(choices, key=visibility)
    return run


def _inlay(world, x, z, y, color):
    if world.get(x, y, z) not in COVER:
        world.paint(x, z, y, y, color)


def decorate(world, claimed, faces, roof_cells, floor_y, roof, opening, key):
    """把图形嵌入墙内，保留窗洞、地板和檐外空间。"""
    run = _frontage(world, claimed, faces, opening)
    if not run:
        return
    signature = crc32(key.encode("utf-8"))
    background, detail, highlight = PALETTES[signature % len(PALETTES)]
    base = floor_y[0]
    lintel = (floor_y + [roof])[1] - 1
    if lintel - base < 2:
        return
    width = min(len(run), (7, 11, 15)[signature % 3])
    nearest = min(range(len(run)), key=lambda i: run[i][0] ** 2 + run[i][1] ** 2)
    start = max(0, min(len(run) - width, nearest - width // 2))
    sign = run[start:start + width]
    for i, (x, z) in enumerate(sign):
        # 橱窗上沿已有连续的实墙，嵌入色带和抽象标识。
        marks = (0, 2, 3, 6) if signature % 2 else (0, 3, 4, 5)
        color = detail if i % 9 in marks else background
        if width > 6 and i in (1, width - 2):
            color = "light"
        _inlay(world, x, z, lintel, color)

    if len(floor_y) < 3 or roof - base < 14:
        return
    level = 1 if signature % 3 else 2
    bottom = floor_y[level]
    top = (floor_y + [roof])[level + 1]
    for i, (x, z) in enumerate(sign):
        if len(floor_y) == level + 1 and (x, z) not in roof_cells:
            continue
        # 在现有墙垛上形成分隔的商业屏，玻璃仍留作窗景。
        if (i + signature) % 5 == 4:
            continue
        for y in range(bottom + 1, top):
            if i in (0, width - 1) and y != bottom + 1:
                continue
            if i == width // 2 and y == top - 1:
                color = "light"
            elif (i + y) % 5 == 0:
                color = highlight
            elif (i + y) % 3 == 0:
                color = detail
            else:
                color = background
            _inlay(world, x, z, y, color)


    if len(floor_y) < 5 or roof - base < 24:
        return
    # 较高的临街楼利用三层的实墙垛形成竖向色条。
    upper = list(zip(floor_y[2:5], (floor_y + [roof])[3:6]))
    for first, last in upper:
        for i, (x, z) in enumerate(sign):
            if first == floor_y[-1] and (x, z) not in roof_cells:
                continue
            if signature % 2:
                if not width // 5 <= i < 3 * width // 5:
                    continue
                for y in range(first + 1, last):
                    color = highlight if i % 2 else background
                    _inlay(world, x, z, y, color)
            else:
                if i in (0, width - 1):
                    continue
                color = background if (i // 3) % 2 else detail
                _inlay(world, x, z, first + 1, color)
