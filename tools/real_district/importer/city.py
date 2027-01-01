"""校验城档配方、区域边缘及只读远景页。"""
from hashlib import sha256
import re
from struct import Struct, iter_unpack

from .bundle import ordinary_file
from .checksum import native_checksum

REGION_NAME = re.compile(r'city\.(-?[0-9]+)\.(-?[0-9]+)\.mwc')
HORIZON = 'city.horizon'
BASE = ('base:air', 'base:bedrock', 'base:stone', 'base:dirt', 'base:grass')
HEIGHT, PILLARS = 384, 256
REGION_SIDE, CHUNK_SIDE = 8, 16
REGION_HEADER = Struct('<4sqq')
INDEX = Struct('<II')
INDEX_END = REGION_HEADER.size + REGION_SIDE ** 2 * INDEX.size
MAX_REGION = INDEX_END + REGION_SIDE ** 2 * (2 + PILLARS * (3 + HEIGHT)) + 8
HORIZON_HEADER = Struct('<8sqqIIH')
PAGE, CELL = 2048, 32


class Grid:
    def __init__(self, bounds):
        x0, z0, x1, z1 = bounds
        self.x0, self.z0 = x0 // CHUNK_SIDE, z0 // CHUNK_SIDE
        self.x1, self.z1 = (x1 - 1) // CHUNK_SIDE, (z1 - 1) // CHUNK_SIDE
        self.rx, self.rz = self.x0 // REGION_SIDE, self.z0 // REGION_SIDE
        self.width = self.x1 // REGION_SIDE - self.rx + 1
        self.depth = self.z1 // REGION_SIDE - self.rz + 1

    def valid_column(self, x, z, i):
        cx = x * REGION_SIDE + i % REGION_SIDE
        cz = z * REGION_SIDE + i // REGION_SIDE
        return self.x0 <= cx <= self.x1 and self.z0 <= cz <= self.z1


def _templates(data, palette_len):
    if len(data) < PILLARS + 2:
        raise ValueError('城市区块柱模板索引缺失')
    count = int.from_bytes(data[:2], 'little')
    if not 1 <= count <= PILLARS or max(data[2:PILLARS + 2]) >= count:
        raise ValueError('城市区块柱模板索引越界')
    at = PILLARS + 2
    for _ in range(count):
        if at + 2 > len(data):
            raise ValueError('城市柱模板过短')
        word = int.from_bytes(data[at:at + 2], 'little')
        length = word & 0x7fff
        at += 2
        if length > HEIGHT or at + length > len(data):
            raise ValueError('城市柱模板长度越界')
        payload = data[at:at + length]
        at += length
        if word & 0x8000:
            if length % 3:
                raise ValueError('城市柱模板游程长度无效')
            runs = list(iter_unpack('<HB', payload))
            if sum(n for n, _ in runs) > HEIGHT or any(n == 0 or slot >= palette_len for n, slot in runs):
                raise ValueError('城市柱模板游程越界')
        elif max(payload, default=0) >= palette_len:
            raise ValueError('城市柱模板材质越界')
    if at != len(data):
        raise ValueError('城市柱模板含多余字节')


def _region(data, x, z, grid, palette_len):
    if not INDEX_END + 8 <= len(data) <= MAX_REGION:
        raise ValueError('城市配方区域文件长度不符')
    magic, stored_x, stored_z = REGION_HEADER.unpack_from(data)
    if (magic, stored_x, stored_z) != (b'MWC1', x, z):
        raise ValueError('城市配方区域坐标或版本不符')
    end = len(data) - 8
    view = memoryview(data)
    columns = set()
    for i, (start, length) in enumerate(INDEX.iter_unpack(view[REGION_HEADER.size:INDEX_END])):
        if not grid.valid_column(x, z, i):
            if start or length:
                raise ValueError('城市配方含越界柱')
            continue
        if not (INDEX_END <= start < start + length <= end):
            raise ValueError('城市配方边缘或内部缺少区块柱')
        columns.add((start, length))
    next_offset = INDEX_END
    for start, length in sorted(columns):
        if start != next_offset:
            raise ValueError('城市配方的模板偏移交叠或不连续')
        _templates(view[start:start + length], palette_len)
        next_offset += length
    if next_offset != end or native_checksum(view[:end], 16) != f'{int.from_bytes(view[end:], "little"):016x}':
        raise ValueError('城市配方区域校验和不符')


def _horizon(path, digest, grid, palette):
    if digest is None:
        raise ValueError('城市存档缺少远景轮廓')
    ordinary_file(path)
    sha = sha256()
    with path.open('rb') as stream:
        header = stream.read(PAGE)
        if len(header) != PAGE:
            raise ValueError('城市远景轮廓头缺失')
        magic, x, z, width, depth, names = HORIZON_HEADER.unpack_from(header)
        end = HORIZON_HEADER.size + names
        encoded = ' '.join(palette).encode('utf-8')
        if ((magic, x, z, width, depth) != (b'MWCITY01', grid.rx, grid.rz, grid.width, grid.depth)
                or end > PAGE or header[HORIZON_HEADER.size:end] != encoded or any(header[end:])):
            raise ValueError('城市远景范围、版本或材质不符')
        sha.update(header)
        for rz in range(z, z + depth):
            for rx in range(x, x + width):
                page = stream.read(PAGE)
                if len(page) != PAGE:
                    raise ValueError('城市远景缺少区域页')
                sha.update(page)
                for i in range(REGION_SIDE ** 2):
                    if not grid.valid_column(rx, rz, i) and any(page[i * CELL:(i + 1) * CELL]):
                        raise ValueError('城市远景含越界区块柱')
                if any((value & 0x1ff) > HEIGHT or (value >> 9) >= len(palette)
                       or bool(value & 0x1ff) != bool(value >> 9)
                       for (value,) in iter_unpack('<H', page)):
                    raise ValueError('城市远景高度或材质越界')
        if stream.read(1) or sha.hexdigest() != digest:
            raise ValueError('城市远景与封存不符')


def check_city(world, files, bounds, palette, read):
    grid = Grid(bounds)
    seen = set()
    for name in files:
        match = REGION_NAME.fullmatch(name)
        if not match:
            continue
        x, z = map(int, match.groups())
        if (name != f'city.{x}.{z}.mwc' or (x, z) in seen
                or not (grid.rx <= x < grid.rx + grid.width and grid.rz <= z < grid.rz + grid.depth)):
            raise ValueError('城市配方区域超出边界或重复')
        seen.add((x, z))
        _region(read(name, limit=MAX_REGION), x, z, grid, len(palette))
    if len(seen) != grid.width * grid.depth:
        raise ValueError('城市配方区域缺失')
    _horizon(world / HORIZON, files.get(HORIZON), grid, palette)
