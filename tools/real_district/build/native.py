"""只读导出一块编辑区，或将变更柱送入原生建档入口。"""
import json
import struct
import subprocess

from .world import PALETTE

LEGACY_BOUNDS = (-250, -250, 250, 250)


def save(exe, directory, world, spawn, changed, previous="-", name=None):
    command = [exe, "import", directory, previous, world.version, *map(str, spawn)]
    if name is not None:
        command.append(name)
    bounds = tuple(getattr(world, "bounds", LEGACY_BOUNDS))
    if bounds != LEGACY_BOUNDS:
        command.extend(["--bounds", *map(str, bounds)])
    with subprocess.Popen(command, stdin=subprocess.PIPE,
                          creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0)) as child:
        with child.stdin as pipe:
            pipe.write((" ".join("base:" + name for name in PALETTE.values()) + "\n").encode())
            for key in sorted(changed):
                x, z = map(int, key.split("_"))
                pipe.write(struct.pack("bb", x, z))
                pipe.write(world.tiles[x, z])
        if child.wait():
            raise RuntimeError("原生建档失败，未发布")


def snapshot(exe, directory, bounds):
    command = [exe, "export", directory, *map(str, bounds)]
    lines = subprocess.check_output(command, creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0)).decode().splitlines()
    materials = {"base:" + value: name for name, value in PALETTE.items()}
    blocks = []
    for line in lines[1:]:
        x, y, z, material = line.split()
        if material not in materials:
            raise ValueError(f"精修材质未登记 {material} @ {x} {y} {z}")
        blocks.append([int(x), int(y), int(z), materials[material]])
    return dict(version=lines[0], blocks=blocks)


if __name__ == "__main__":
    import sys

    print(json.dumps(snapshot(sys.argv[1], sys.argv[2], sys.argv[3:])))
