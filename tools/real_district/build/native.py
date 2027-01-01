"""只读导出一块编辑区，或将变更柱送入原生建档入口。"""
from contextlib import nullcontext
import json
import struct
import subprocess

from . import horizon
from .progress import counted, status
from .world import HEIGHT, PALETTE

LEGACY_BOUNDS = (-250, -250, 250, 250)
TILE_SIZE = 256 * HEIGHT


def packed_column(tile):
    if len(tile) != TILE_SIZE:
        raise ValueError("体素柱长度异常")
    data = bytes(tile)
    dictionary = {}
    indices = bytearray(256)
    for i, start in enumerate(range(0, TILE_SIZE, HEIGHT)):
        pillar = data[start:start + HEIGHT]
        indices[i] = dictionary.setdefault(pillar, len(dictionary))
    prefixes = [pillar.rstrip(b'\0') for pillar in dictionary]
    if 256 + 2 * len(prefixes) + sum(map(len, prefixes)) >= TILE_SIZE:
        return b'\0\0' + data
    encoded = bytearray(struct.pack('<H', len(prefixes)))
    encoded.extend(indices)
    for prefix in prefixes:
        encoded.extend(struct.pack('<H', len(prefix)))
        encoded.extend(prefix)
    return encoded


def column_header(bounds):
    xmin, zmin, xmax, zmax = bounds
    lo = min(xmin, zmin) // 16
    hi = (max(xmax, zmax) - 1) // 16
    if -128 <= lo and hi <= 127:
        return struct.Struct('<bb')
    if -32768 <= lo and hi <= 32767:
        return struct.Struct('<hh')
    return struct.Struct('<qq')


def save(exe, directory, world, spawn, changed, previous="-", name=None):
    command = [exe, "import-packed", directory, previous, world.version, *map(str, spawn)]
    if name is not None:
        command.append(name)
    bounds = tuple(getattr(world, "bounds", LEGACY_BOUNDS))
    city = horizon.enabled(bounds)
    base = previous == '-'
    if city and base:
        horizon.require_bridge(exe)
        command[1] = 'import-city'
        status('分层写入城市配方与远景轮廓', 44)
    if bounds != LEGACY_BOUNDS:
        command.extend(["--bounds", *map(str, bounds)])
    coords = (tuple(map(int, key.split('_'))) for key in changed)
    # 按存档区域发送整组柱，顺序访问磁盘缓存并尽量一次写完同一区域。
    coords = sorted(coords, key=lambda p: (p[1] // 8, p[0] // 8, p[1], p[0]))
    header = column_header(bounds)
    with subprocess.Popen(command, stdin=subprocess.PIPE,
                          bufsize=256 * 1024,
                          creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0)) as child:
        with child.stdin as pipe, (horizon.Horizon(directory, bounds, base) if city else nullcontext()) as skyline:
            pipe.write((" ".join("base:" + name for name in PALETTE.values()) + "\n").encode())
            last = payload = surface = None
            phase = ('传输原生区块柱', 44, 48) if previous == '-' else ('传输精修柱', 54, 57)
            for x, z in counted(coords, len(coords), *phase):
                tile = world.tiles[x, z]
                if tile != last:
                    last = bytes(tile)
                    payload = packed_column(last)
                    if skyline:
                        surface = horizon.sample(last)
                if skyline:
                    skyline.put(x, z, surface)
                pipe.write(header.pack(x, z))
                pipe.write(payload)
        status('等待原生存档写入并读回', 48 if previous == '-' else 57)
        if child.wait():
            raise RuntimeError("原生建档失败，未发布")
        if skyline:
            skyline.finish(directory)


def _blocks(lines):
    materials = {"base:" + value: name for name, value in PALETTE.items()}
    blocks = []
    for line in lines:
        x, y, z, material = line.split()
        if material not in materials:
            raise ValueError(f"精修材质未登记 {material} @ {x} {y} {z}")
        blocks.append([int(x), int(y), int(z), materials[material]])
    return blocks


def snapshot(exe, directory, bounds):
    command = [exe, "export", directory, *map(str, bounds)]
    lines = subprocess.check_output(command, creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0)).decode().splitlines()
    return dict(version=lines[0], blocks=_blocks(lines[1:]))


def snapshots(exe, directory, boxes):
    boxes = [' '.join(map(str, box)) for box in boxes]
    if not boxes:
        return []
    command = [exe, "export-batch", directory]
    output = subprocess.check_output(command, input='\n'.join(boxes).encode(),
                                     creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
    version, _, data = output.decode().partition('\n')
    groups = data.split('@\n')
    if groups[0] or len(groups) != len(boxes) + 1:
        raise ValueError("原生批量导出段数不符")
    return [dict(version=version, blocks=_blocks(group.splitlines())) for group in groups[1:]]


if __name__ == "__main__":
    import sys

    print(json.dumps(snapshot(sys.argv[1], sys.argv[2], sys.argv[3:])))
