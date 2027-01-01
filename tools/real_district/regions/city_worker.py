"""进程只读取全局地势和轮廓，绘制可唯一归属当前核心的体素柱。"""
import numpy as np

from .. import buildings
from ..build.world import World, scratch_path
from . import city_cache
from .city_ground import Ground
from .city_layout import Plots, halo, shape
from .terrain import lamps
from .terrain_tiles import TerrainTiles

_worker = None


class Worker:
    def __init__(self, cache, scratch, bounds, selection, level):
        self.cache = cache
        self.scratch = scratch
        self.bounds = bounds
        self.selection = selection
        self.level = level
        self.ground = Ground(cache, bounds)
        owners = np.memmap(scratch / 'owners.u32', mode='r+', dtype='<u4', shape=shape(bounds))
        self.plots = Plots(scratch, bounds, selection, owners)
        self.featured = None

    def claim(self, core):
        self.plots.claim(core, self.ground.roads.cells)

    def generate(self, core):
        if self.featured is None:
            self.featured = self.plots.featured()
        scope = halo(core, self.bounds)
        world = World(bounds=scope)
        world.surface, world.roads = self.ground.surface, self.ground.roads
        heights, materials = self.ground.excerpt(scope)
        world.use_terrain(TerrainTiles(scope, heights, materials, self.level))
        try:
            xmin, zmin, xmax, zmax = core
            nearby = self.entrances(world)
            doors = [door for door in nearby if xmin <= door['x'] < xmax and zmin <= door['z'] < zmax]
            count = lamps(world, nearby, bounds=core)
            path = city_cache.path_for(self.cache, core)
            city_cache.save(path, self.scratch / path.name, core, world, doors, count)
        finally:
            world.close()

    def entrances(self, world):
        selected = self.plots.nearby(world.bounds)
        selected.sort(key=lambda i: (self.plots.records[i][0][1] // 128,
                                     self.plots.records[i][0][0] // 128))
        doors = []
        for index in selected:
            plot = self.plots.row(index)
            cells = self.plots.cells(index)
            if not cells:
                continue
            door = buildings.generate_plot(world, self.selection, self.plots, plot, cells,
                                           self.featured, clipped=True)
            if door is not None:
                source = door['height_source']
                door['height_source'] = plot.get('height_source', 'render_estimate' if source == 'measured' else source)
                doors.append(door)
        return doors


def start(cache, scratch, bounds, selection, level):
    global _worker
    scratch_path.set(scratch)
    _worker = Worker(cache, scratch, bounds, selection, level)


def claim(core):
    _worker.claim(core)


def generate(core):
    _worker.generate(core)
