"""全区共用米制坐标，16×16 柱按区块对齐。"""
from collections.abc import Mapping
from hashlib import sha256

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
        return self.heights[(z - zmin) * (xmax - xmin) + x - xmin]


class World:
    low, high = -250, 250

    def __init__(self, version="sample", *, bounds=(-250, -250, 250, 250)):
        self.version = version
        self.bounds = bounds
        self.low = min(bounds[:2])
        self.high = max(bounds[2:])
        self.surface, self.roads, self.tiles = {}, {}, {}

    def contains(self, x, z):
        xmin, zmin, xmax, zmax = self.bounds
        return xmin <= x < xmax and zmin <= z < zmax

    def ground(self, x, z):
        return self.surface[x, z]

    def paint(self, x, z, y0, y1, material):
        if not (self.contains(x, z) and 0 <= y0 <= y1 < HEIGHT):
            raise ValueError((x, z, y0, y1, material))
        key = x // 16, z // 16
        tile = self.tiles.get(key)
        if not isinstance(tile, bytearray):
            tile = self.tiles[key] = bytearray(tile if tile is not None else 256 * HEIGHT)
        start = ((z % 16) * 16 + x % 16) * HEIGHT
        tile[start + y0:start + y1 + 1] = CODES[material] * (y1 - y0 + 1)

    def get(self, x, y, z):
        tile = self.tiles.get((x // 16, z // 16))
        if tile is None or not 0 <= y < HEIGHT:
            return 'air'
        return NAMES[tile[((z % 16) * 16 + x % 16) * HEIGHT + y]]

    def hashes(self):
        return {f'{x}_{z}': sha256(self.tiles[x, z]).hexdigest() for x, z in sorted(self.tiles)}
