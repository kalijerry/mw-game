"""先写自动底图，再用强关联该版底图的独立补丁建试玩副本。"""
from collections import deque
from math import floor, isfinite
from pathlib import Path

import numpy as np

from .. import edits
from ..build import horizon, native
from ..build.entrance_records import write_entrances
from ..build.progress import status
from ..build.__main__ import digest, index, read, write
from ..build.preview import draw
from ..build.world import PALETTE
from .heights import resolve
from .terrain import make
from .nearby import nearest_walks
from .vectors import extract


class WorkCopy:
    """只记录实际触碰的体素。精修时读到的始终是叠加后的值。"""
    def __init__(self, world):
        self.world = world
        self.before = {}

    def __getattr__(self, key):
        return getattr(self.world, key)

    def paint(self, x, z, y0, y1, material):
        for y in range(y0, y1 + 1):
            self.before.setdefault((x, y, z), self.world.get(x, y, z))
        self.world.paint(x, z, y0, y1, material)

    def patch(self):
        current = {cell: self.world.get(*cell) for cell in self.before}
        return edits.diff(self.world.version, self.before, current)


def clear(w, x, y, z):
    return (w.get(x, y-1, z) not in ('air', 'water') and
            w.get(x, y, z) == w.get(x, y+1, z) == 'air')


def inside(w, x, z):
    left,top,right,bottom = w.bounds
    return left <= x < right and top <= z < bottom


def route(w, doors, origin=None):
    """检查从路面到门内一格的离散可达性。与物理控制器实走分开报告。"""
    if origin is None:
        starts = nearest_walks(w, clear, 1)
        if not starts:
            raise ValueError('没有可用的步行出生位置')
        _, x, z = starts[0]
        origin = x, w.ground(x, z)+1, z
    if not clear(w, *origin):
        raise ValueError('出生位置无净空')
    targets = {}
    for door in doors:
        x, z, dx, dz, y = (door[k] for k in ('x', 'z', 'dx', 'dz', 'y'))
        target = x + dx, z + dz
        if (target in w.surface and clear(w, x, y, z) and clear(w, x-dx, y, z-dz)
                and abs(w.ground(*target)+1-y) <= 1):
            targets[target] = door['id']
    x, _, z = origin
    pending, seen = deque([(x, z, 0)]), {(x, z)}
    while pending:
        x, z, length = pending.popleft()
        if (x, z) in targets:
            return origin, dict(door=targets[x, z], steps=length+2)
        for p in ((x-1, z), (x+1, z), (x, z-1), (x, z+1)):
            if p in seen or p not in w.surface or w.roads.get(p) == 'water':
                continue
            y = w.ground(*p)
            if abs(y-w.ground(x, z)) <= 1 and clear(w, p[0], y+1, p[1]):
                pending.append((*p, length+1))
                seen.add(p)
    raise ValueError('没有可达的临街入口')


def prepare(bridge, folder, scene, manifest, cache, *, generator=make, progress=None):
    data, heights = extract(cache, scene.CENTER, manifest, height_context=True)
    try:
        world, doors, lamps, report = populate(data, heights, manifest, generator, progress)
    finally:
        if isinstance(heights, np.memmap):
            heights._mmap.close()
    return save_base(bridge, folder, scene, manifest, world, doors, lamps, data, report, progress)


def populate(data, heights, manifest, generator, progress):
    if progress:
        progress(f'核对 {len(data["buildings"]):,} 个建筑轮廓和楼高', 29)
    data['buildings'], report = resolve(data['buildings'], manifest, context=data.pop('height_context'))
    if progress:
        progress(f'生成 {heights.shape[1]} × {heights.shape[0]} 格地形、街道和建筑', 34)
    return (*generator(data, heights, manifest['gain']), report)


def save_base(bridge, folder, scene, manifest, world, doors, lamps, data, report, progress):
    start = getattr(scene, 'START', None)
    origin = None
    if start is not None:
        x, z = start
        origin = x, world.ground(x, z) + 1, z
    status('定位出生点与可达入口', 42)
    spawn, access = route(world, doors, origin)
    status(f'核对 {len(world.tiles):,} 个区块柱的内容', 43)
    columns = world.hashes()
    world.version = digest([manifest, PALETTE, columns])
    if progress:
        progress(f'写入 {len(columns):,} 个原生区块柱', 44)
    folder.mkdir(parents=True)
    native.save(bridge, folder / 'base', world, spawn, columns, name=scene.NAME,
                city=horizon.enabled(world.bounds))
    write(folder / 'inputs.json', manifest)
    write_entrances(folder, doors)
    write(folder / 'height-report.json', report)
    write(folder / 'base-info.json', dict(version=world.version, columns=columns, spawn=spawn,
                                         access=access, lamps=lamps, footprints=len(data['buildings']),
                                         estimated=report['summary']['estimated']))
    status('绘制自动底图预览', 50)
    draw(world, folder / 'base.png')
    return world, doors, data, spawn


def check_views(world, views):
    for key in ('street', 'above'):
        x, y, z, yaw, pitch = views[key]
        if not (all(map(isfinite, views[key])) and inside(world,x,z)
                and 0 < y < 384 and -90 <= pitch <= 90):
            raise ValueError(f'机位越界 {key}')
        if world.get(floor(x), floor(y), floor(z)) != 'air':
            raise ValueError(f'镜头被遮挡 {key}')


def finish(bridge, folder, scene, world, doors, data, spawn, patch=None):
    baseline = world.hashes()
    copy = WorkCopy(world)
    views = scene.polish(copy, doors, data)
    report = views.pop('report', {})
    proposal = copy.patch()
    edits.apply(world, proposal, reverse=True)
    if world.hashes() != baseline:
        raise ValueError('精修修改了未登记的体素')
    patch = proposal if patch is None else patch
    if not edits.apply(world, patch):
        raise ValueError('精修为空')
    check_views(world, views)
    if clear(world, *spawn):
        spawn, access = route(world, doors, spawn)
    else:
        spawn, access = route(world, doors)
    final = world.hashes()
    changed = sorted(k for k in final if final[k] != baseline[k])
    source = Path(__file__).with_name('SOURCES.md')
    notices = source.read_bytes()
    if read(folder / 'inputs.json').get('supplemental_heights'):
        supplemental = source.parent.parent / 'elevation' / 'SOURCES.md'
        if not supplemental.is_file():
            raise ValueError('缺少补充高度来源说明')
        notices += b'\n\n' + supplemental.read_bytes()
    native.save(bridge, folder / 'world', world, spawn, changed, 'base', scene.NAME,
                city=horizon.enabled(world.bounds))
    (folder / 'world' / 'SOURCE.txt').write_bytes(notices)
    status('绘制精修预览并登记改动', 58)
    draw(world, folder / 'final.png')
    write(folder / 'patch.json', patch)
    info = dict(name=scene.NAME, version=world.version, edits=len(patch['changes']), dirty=len(changed),
                entries=len(doors), spawn=spawn, access=access, report=report, views=views,
                files=index(folder / 'world'))
    write(folder / 'result.json', info)
    return info
