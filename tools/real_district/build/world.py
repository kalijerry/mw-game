"""固定全区坐标，16×16 柱按区块对齐。自动与人工阶段共用同一套材质名。"""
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


class World:
    low, high = -250, 250

    def __init__(self, version="sample"):
        self.version = version
        self.surface, self.roads, self.tiles = {}, {}, {}

    def ground(self, x, z):
        return self.surface[x, z]

    def paint(self, x, z, y0, y1, material):
        if not (self.low <= x < self.high and self.low <= z < self.high and 0 <= y0 <= y1 < HEIGHT):
            raise ValueError((x, z, y0, y1, material))
        key = x // 16, z // 16
        if key not in self.tiles:
            self.tiles[key] = bytearray(256 * HEIGHT)
        start = ((z % 16) * 16 + x % 16) * HEIGHT
        self.tiles[key][start + y0:start + y1 + 1] = CODES[material] * (y1 - y0 + 1)

    def get(self, x, y, z):
        tile = self.tiles.get((x // 16, z // 16))
        if tile is None or not 0 <= y < HEIGHT:
            return 'air'
        return NAMES[tile[((z % 16) * 16 + x % 16) * HEIGHT + y]]

    def hashes(self):
        return {f'{x}_{z}': sha256(self.tiles[x, z]).hexdigest() for x, z in sorted(self.tiles)}
