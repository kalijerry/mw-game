"""全区共用米制坐标，16×16 柱按区块对齐。"""
from collections.abc import Mapping
from contextvars import ContextVar
from hashlib import sha256

from .tile_store import TileStore

scratch_path = ContextVar('district_scratch_path', default=None)
HEIGHT = 384
PALETTE = {
    'air': 'air', 'bedrock': 'bedrock', 'stone': 'stone', 'soil': 'dirt', 'grass': 'grass', 'leaves': 'leaves',
    'asphalt': 'concrete_gray', 'pavement': 'deco_stone_brick', 'metal': 'iron_block',
    'wood': 'planks', 'glass': 'glass', 'light': 'vault_crystal_lamp', 'brick': 'ruin_brick',
    'concrete': 'concrete_light_gray', 'gray': 'vault_slate', 'slab': 'plank_slab',
    'stair_n': 'plank_stairs', 'stair_e': 'plank_stairs:east',
    'stair_s': 'plank_stairs:south', 'stair_w': 'plank_stairs:west',
    **{k: 'concrete_' + k for k in ('white', 'black', 'yellow', 'blue', 'red', 'orange', 'green')},
    'purple': 'concrete_violet', 'water': 'water',
}
NAMES = tuple(PALETTE)
CODES = {k: bytes([i]) for i, k in enumerate(NAMES)}


class Surface(Mapping):
    """完整场地每列只存一个标高字节。"""
    def __init__(self, bounds, heights):
        self.bounds = bounds
        self.heights = heights

    def __len__(self):
        return len(self.heights)

    def __iter__(self):
        xmin, zmin, xmax, zmax = self.bounds
        return ((x, z) for z in range(zmin, zmax) for x in range(xmin, xmax))

    def __contains__(self, key):
        xmin, zmin, xmax, zmax = self.bounds
        x, z = key
        return xmin <= x < xmax and zmin <= z < zmax

    def __getitem__(self, key):
        if key not in self:
            raise KeyError(key)
        xmin, zmin, xmax, _ = self.bounds
        x, z = key
        return int(self.heights[(z - zmin) * (xmax - xmin) + x - xmin])


class World:
    low, high = -250, 250

    def __init__(self, version="sample", *, bounds=(-250, -250, 250, 250)):
        self.version = version
        self.bounds = bounds
        self.low = min(bounds[:2])
        self.high = max(bounds[2:])
        self.surface, self.roads, self.tiles = {}, {}, {}

    def use_terrain(self, source):
        self.tiles = TileStore(source, scratch=scratch_path.get())

    def close(self):
        if isinstance(self.tiles, TileStore):
            self.tiles.close()

    def contains(self, x, z):
        xmin, zmin, xmax, zmax = self.bounds
        return xmin <= x < xmax and zmin <= z < zmax

    def ground(self, x, z):
        return self.surface[x, z]

    def paint(self, x, z, y0, y1, material):
        if not (self.contains(x, z) and 0 <= y0 <= y1 < HEIGHT):
            raise ValueError((x, z, y0, y1, material))
        start = ((z % 16) * 16 + x % 16) * HEIGHT + y0
        data = CODES[material] * (y1 - y0 + 1)
        self._edit_tile(x, z)[start:start + len(data)] = data

    def paint_profile(self, x, z, base, runs):
        if (not self.contains(x, z) or
                any(not (0 <= base + offset <= base + offset + len(data) <= HEIGHT)
                    for offset, data in runs)):
            raise ValueError((x, z, base, runs))
        if not runs:
            return
        start = ((z % 16) * 16 + x % 16) * HEIGHT + base
        tile = self._edit_tile(x, z)
        for offset, data in runs:
            first = start + offset
            tile[first:first + len(data)] = data

    def _edit_tile(self, x, z):
        key = x // 16, z // 16
        if isinstance(self.tiles, TileStore):
            return self.tiles._edit(key)
        tile = self.tiles.get(key)
        if not isinstance(tile, bytearray):
            tile = self.tiles[key] = bytearray(tile if tile is not None else 256 * HEIGHT)
        return tile

    def get(self, x, y, z):
        if not 0 <= y < HEIGHT:
            return 'air'
        if isinstance(self.tiles, TileStore):
            return NAMES[self.tiles.cell(x, y, z, HEIGHT)]
        tile = self.tiles.get((x // 16, z // 16))
        if tile is None:
            return 'air'
        return NAMES[tile[((z % 16) * 16 + x % 16) * HEIGHT + y]]

    def hashes(self):
        if isinstance(self.tiles, TileStore):
            return {f'{x}_{z}': value for (x, z), value in self.tiles.hashes()}
        return {f'{x}_{z}': sha256(self.tiles[x, z]).hexdigest() for x, z in sorted(self.tiles)}
