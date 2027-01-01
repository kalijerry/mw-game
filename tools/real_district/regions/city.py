"""对大选区并行制作地块，合成共享全局坐标的可编辑世界。"""
from concurrent.futures import ProcessPoolExecutor, as_completed
from contextlib import contextmanager
from multiprocessing import get_context
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from ..build.progress import status
from ..build.world import World
from ..buildings import entrance_order
from . import city_cache, city_ground, city_worker, terrain
from .city_layout import cores, shape, write_plots
from .extent import LEGACY, bounds, field


@contextmanager
def _exclusive(folder):
    # 操作系统在进程退出时释放锁，留下的空文件不挡住补跑。
    with (folder / 'build.lock').open('a+b') as guard:
        try:
            guard.seek(0)
            if os.name == 'nt':
                import msvcrt
                msvcrt.locking(guard.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl
                fcntl.flock(guard.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError as exc:
            raise ValueError('已有进程正在制作这些地块') from exc
        yield


def _run(executor, fn, areas):
    jobs = {executor.submit(fn, core): core for core in areas}
    try:
        for future in as_completed(jobs):
            future.result()
            yield jobs[future]
    finally:
        for future in jobs:
            future.cancel()


def _ready(cache, areas):
    complete, pending = [], []
    total = len(areas)
    for done, core in enumerate(areas, 1):
        block = city_cache.load(city_cache.path_for(cache, core), core)
        if block is None:
            pending.append(core)
        else:
            complete.append(block)
        status(f'核验地块 {done:,} / {total:,} · 可复用 {len(complete):,}', 36)
    return complete, pending


def _build(cache, scratch, field_bounds, selection, workers, level, data, areas, complete, pending):
    write_plots(scratch, data['buildings'])
    depth, width = shape(field_bounds)
    with (scratch / 'owners.u32').open('wb') as stream:
        stream.truncate(depth * width * 4)
    init = cache, scratch, field_bounds, selection, level
    total, reused = len(areas), len(complete)
    status(f'分配建筑用地 0 / {total:,} · {workers} 个进程', 36)
    with ProcessPoolExecutor(max_workers=workers, mp_context=get_context('spawn'),
                             initializer=city_worker.start, initargs=init) as pool:
        for done, _ in enumerate(_run(pool, city_worker.claim, areas), 1):
            status(f'分配建筑用地 {done:,} / {total:,}', 36 + 2 * done // total)
        status(f'制作地块 {reused:,} / {total:,} · 已复用 {reused:,}', 38)
        for core in _run(pool, city_worker.generate, pending):
            block = city_cache.load(city_cache.path_for(cache, core), core)
            if block is None:
                raise ValueError(f'地块未完成校验 {core}')
            complete.append(block)
            done = len(complete)
            status(f'制作地块 {done:,} / {total:,} · 已复用 {reused:,}', 38 + 4 * done // total)


def _assemble(cache, field_bounds, level, blocks):
    doors = sorted((door for block in blocks for door in block.doors), key=entrance_order)
    if not doors:
        raise ValueError('无可用入口')
    if len(doors) != len({door['id'] for door in doors}):
        raise ValueError('地块中有重复建筑入口')
    ground = city_ground.Ground(cache, field_bounds, mutable_roads=True)
    world = World(bounds=field_bounds)
    world.surface, world.roads = ground.surface, ground.roads
    try:
        world.use_terrain(city_cache.CityTiles(field_bounds, ground, level, blocks))
    except BaseException:
        ground.close()
        raise
    return world, doors, sum(block.lamps for block in blocks)


def make(data, elevation, gain, *, cache, workers):
    """从冻结的全局地理输入并行生成原生场地，可在重试时复用已完成地块。"""
    if type(workers) is not int or not 1 <= workers <= 4:
        raise ValueError('街区制作进程数须为 1 至 4')
    extent = data.get('extent_m', LEGACY)
    dimensions = field(extent)
    if dimensions == LEGACY:
        return terrain.make(data, elevation, gain)
    field_bounds, selection = bounds(dimensions), bounds(extent)
    if elevation.shape != dimensions[::-1]:
        raise ValueError('高程网格与场地范围不一致')
    areas = tuple(cores(field_bounds))
    status(f'准备全局高程与道路 · {len(areas):,} 块', 34)
    cache = Path(cache).resolve() / city_ground.identity(data, elevation, gain)
    cache.mkdir(parents=True, exist_ok=True)
    with _exclusive(cache), TemporaryDirectory(prefix='.work-', dir=cache) as temp:
        scratch = Path(temp)
        level = city_ground.prepare(cache, scratch, field_bounds, selection, data, elevation, gain)
        complete, pending = _ready(cache, areas)
        if pending:
            _build(cache, scratch, field_bounds, selection, workers, level, data, areas, complete, pending)
        else:
            status(f'已复用全部 {len(areas):,} 个地块', 42)
        return _assemble(cache, field_bounds, level, complete)
