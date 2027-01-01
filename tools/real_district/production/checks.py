"""原生读回、补丁复验和镜头检查。"""
from math import floor, isfinite

from ..build import native
from ..build.__main__ import write
from ..regions.pipeline import clear
from .storage import index
from .walk import verify


def gate(scene, info, world, doors, original, strict):
    for name in ('street', 'above', 'night'):
        if name == 'night' and name not in info['views'] and not strict:
            continue
        pose = info['views'][name]
        x, y, z, _, pitch = pose
        if not all(map(isfinite, pose)) or not (-250 <= x < 250 and -250 <= z < 250
                                               and 0 < y < 384 and -90 <= pitch <= 90):
            raise ValueError(f'非法机位 {name}')
        if world.get(floor(x), floor(y), floor(z)) != 'air':
            raise ValueError(f'镜头穿模 {name}')
    if strict and not any(type(n) in (float, int) and n > 0 for n in info['report'].values()):
        raise ValueError(f'{scene.NAME} 缺少精修计数')
    blocked = set(original) - set(openings(world, doors))
    if blocked:
        raise ValueError(f'精修阻断原有入口 {sorted(blocked)[:6]}')


def openings(world, doors):
    return [d['id'] for d in doors if all(
        clear(world, d['x']-s*d['dx'], d['y'], d['z']-s*d['dz']) for s in (0, 1))]


def audit(folder, bridge, world, doors, info):
    walk, door = verify(bridge, folder / 'world', doors, info['spawn'])
    x, y, z = door['x'], door['y'], door['z']
    points = [info['spawn'], (x, y, z), (x-door['dx'], y, z-door['dz'])]
    for x, y, z in points:
        check = native.snapshot(bridge, folder / 'world', (x, y-1, z, x, y+1, z))
        if check['version'] != world.version or check['blocks'] != [[x, y-1, z, world.get(x, y-1, z)]]:
            raise ValueError(f'落盘后地板或净空不一致 {(x,y,z)}')
    if index(folder / 'world') != info['files']:
        raise ValueError('存档读回时文件变动')
    write(folder / 'audit.json', dict(readback=points, clear_entries=len(openings(world, doors)),
                                      access=info['access'], version=world.version, walk=walk))
