"""原生读回、补丁复验和镜头检查。"""
from math import floor, isfinite

from ..build import native
from ..build.progress import status
from ..build.__main__ import write
from ..regions.pipeline import clear, inside
from .storage import index
from .walk import verify


def gate(scene, info, world, doors, original, strict):
    for name in ('street', 'above', 'night'):
        if name == 'night' and name not in info['views'] and not strict:
            continue
        pose = info['views'][name]
        x, y, z, _, pitch = pose
        if not all(map(isfinite, pose)) or not (inside(world,x,z) and 0 < y < 384 and -90 <= pitch <= 90):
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


def border_probes(world):
    left,top,right,bottom = world.bounds
    if (right-left,bottom-top)==(500,500):
        return []
    result = [(x,z) for x in (left,right-1) for z in (top,bottom-1)]
    if right>250:
        result.extend([(-251,0),(250,0)])
    if bottom>250:
        result.extend([(0,-251),(0,250)])
    # 跨越旧的有符号单字节柱坐标时，抽查接缝两侧及两个方向。
    for edge in (-2048, 2048, -8192, 8192):
        for offset in (edge-1,edge):
            if right>abs(edge):
                result.append((offset,0))
            if bottom>abs(edge):
                result.append((0,offset))
    return list(dict.fromkeys(result))


def check_borders(world, bridge, path):
    probes = []
    boxes = []
    for x,z in border_probes(world):
        y = world.ground(x,z)
        boxes.append((x,max(0,y-2),z,x,min(383,y+2),z))
    snapshots = native.snapshots(bridge,path,boxes)
    for (x,low,z,_,high,_), actual in zip(boxes,snapshots,strict=True):
        y = world.ground(x,z)
        expected = [[x,h,z,world.get(x,h,z)] for h in range(low,high+1) if world.get(x,h,z)!='air']
        if actual['version'] != world.version or actual['blocks'] != expected or not expected:
            raise ValueError(f'原生场地边缘读回不一致 {(x,z)}')
        probes.append((x,y,z))
    return probes


def audit(folder, bridge, world, doors, info):
    walk, door = verify(bridge, folder / 'world', doors, info['spawn'])
    status('实走通过，正在核对出生点、入口和跨块接缝', 64)
    x, y, z = door['x'], door['y'], door['z']
    points = [info['spawn'], (x, y, z), (x-door['dx'], y, z-door['dz'])]
    boxes = [(x, y-1, z, x, y+1, z) for x,y,z in points]
    checks = native.snapshots(bridge, folder / 'world', boxes)
    for (x,y,z), check in zip(points, checks, strict=True):
        if check['version'] != world.version or check['blocks'] != [[x, y-1, z, world.get(x, y-1, z)]]:
            raise ValueError(f'落盘后地板或净空不一致 {(x,y,z)}')
    probes = check_borders(world,bridge,folder/'world')
    if index(folder / 'world') != info['files']:
        raise ValueError('存档读回时文件变动')
    write(folder / 'audit.json', dict(readback=points, clear_entries=len(openings(world, doors)),
                                      access=info['access'], version=world.version, walk=walk,
                                      bounds=world.bounds, edge_readback=probes))
