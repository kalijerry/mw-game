"""以不可变的标高和材质索引重建世界原生体素柱。"""
from functools import lru_cache
from hashlib import sha256

from ..build.world import CODES, HEIGHT

MATERIALS = ('air', 'grass', 'pavement', 'asphalt', 'water', 'grass', 'pavement', 'asphalt')
GRASS, PAVEMENT, ASPHALT, WATER, BRIDGE_OFFSET = 1, 2, 3, 4, 4


def column(ground_y, material, water_y=None):
    if material == 'air':
        return bytes(HEIGHT)
    soil_y = ground_y if water_y is None else water_y - 3
    base = CODES['bedrock'] + CODES['stone'] * (soil_y - 2) + CODES['soil'] * 2
    if water_y is None:
        base = base[:-1] + CODES[material]
    else:
        base += CODES['water'] * 3
        if material != 'water':
            base += b'\0' * (ground_y - water_y - 2) + CODES['gray'] + CODES[material]
    return base.ljust(HEIGHT, b'\0')


def _pack(columns, materials, heights):
    if materials == materials[:1] * 256 and heights == heights[:1] * 256:
        return columns[materials[0]][heights[0]] * 256
    return b''.join(columns[mat][y] for mat, y in zip(materials, heights))


class TerrainTiles:
    tile_bytes = 256 * HEIGHT

    def __init__(self, bounds, heights, materials, level):
        self.bounds = bounds
        xmin, zmin, xmax, zmax = bounds
        self.width = xmax - xmin
        self.xs = range(xmin // 16, (xmax - 1) // 16 + 1)
        self.zs = range(zmin // 16, (zmax - 1) // 16 + 1)
        self.heights = heights
        self.materials = materials
        columns = tuple(tuple(column(y, material, level if i >= WATER else None)
                              for y in range(191)) for i, material in enumerate(MATERIALS))
        self.columns = columns
        self.top_codes = b''.join(CODES[material] for material in MATERIALS).ljust(256, b'\0')
        self.top_levels = tuple(bytes(len(data.rstrip(b'\0')) for data in variants)
                                for variants in columns)
        tile = lru_cache(maxsize=32)(lambda mats, ys: _pack(columns, mats, ys))
        self._tile = tile
        self._digest = lru_cache(maxsize=4096)(
            lambda mats, ys: sha256(tile(mats, ys)).hexdigest())

    def __len__(self):
        return len(self.xs) * len(self.zs)

    def __contains__(self, key):
        x, z = key
        return x in self.xs and z in self.zs

    def __iter__(self):
        return ((x, z) for z in self.zs for x in self.xs)

    def _layout(self, key):
        tx, tz = key
        x, z = tx * 16, tz * 16
        xmin, zmin, xmax, zmax = self.bounds
        x0, z0 = max(x, xmin), max(z, zmin)
        x1, z1 = min(x + 16, xmax), min(z + 16, zmax)
        start = (z0 - zmin) * self.width + x0 - xmin
        starts = range(start, start + self.width * (z1 - z0), self.width)
        count = x1 - x0
        if x0 == x and z0 == z and x1 == x + 16 and z1 == z + 16:
            return tuple(b''.join(raw[i:i + 16] for i in starts)
                         for raw in (self.materials, self.heights))
        left, right = bytes(x0 - x), bytes(x + 16 - x1)
        north, south = bytes((z0 - z) * 16), bytes((z + 16 - z1) * 16)
        return tuple(north + b''.join(left + raw[i:i + count] + right for i in starts) + south
                     for raw in (self.materials, self.heights))

    def __getitem__(self, key):
        return self._tile(*self._layout(key))

    def digest(self, key):
        return self._digest(*self._layout(key))

    def cell(self, x, y, z):
        xmin, zmin, xmax, zmax = self.bounds
        if xmin <= x < xmax and zmin <= z < zmax:
            index = (z - zmin) * self.width + x - xmin
            return self.columns[self.materials[index]][self.heights[index]][y]
        return 0

    def top(self, key):
        materials, heights = self._layout(key)
        return (materials.translate(self.top_codes),
                bytes(self.top_levels[mat][y] for mat, y in zip(materials, heights)))
