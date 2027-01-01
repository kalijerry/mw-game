"""将完整核心的体素覆盖与入口原子提交，按需解压单柱。"""
from collections import OrderedDict
from dataclasses import dataclass
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path
import struct
from zlib import compress, compressobj, decompress, decompressobj, error as CompressionError

from ..build.entrance_records import json_bytes
from ..build.world import HEIGHT
from .terrain_tiles import TerrainTiles

TAIL = struct.Struct('<Q32s')
TILE_BYTES = 16 * 16 * HEIGHT
COMPRESSED_META = b'\0MWZ1'


def path_for(folder, core):
    return folder / f'{core[0]}_{core[1]}.block'


def _hash_prefix(stream, length):
    digest = sha256()
    stream.seek(0)
    while length:
        payload = stream.read(min(length, 1024 * 1024))
        if not payload:
            raise ValueError('地块缓存意外结束')
        digest.update(payload)
        length -= len(payload)
    return digest.digest()


def _metadata(core, columns, doors, lamps):
    yield b'{"core":' + json_bytes(core)
    yield b',"columns":' + json_bytes(columns)
    yield b',"lamps":' + json_bytes(lamps) + b',"doors":['
    for i, door in enumerate(doors):
        if i:
            yield b','
        yield json_bytes(door)
    yield b']}'


def _write_metadata(stream, core, columns, doors, lamps):
    start = stream.tell()
    if not doors and len(columns) < 8:
        return stream.write(b''.join(_metadata(core, columns, doors, lamps)))
    stream.write(COMPRESSED_META)
    encoder = compressobj(level=1)
    for part in _metadata(core, columns, doors, lamps):
        stream.write(encoder.compress(part))
    stream.write(encoder.flush())
    return stream.tell() - start


def save(path, staged, core, world, doors, lamps):
    columns = []
    xmin, zmin, xmax, zmax = core
    with staged.open('w+b') as stream:
        for x, z in sorted(world.tiles.changed()):
            if not (xmin // 16 <= x <= (xmax - 1) // 16 and zmin // 16 <= z <= (zmax - 1) // 16):
                continue
            tile = world.tiles[x, z]
            packed = compress(tile, 1)
            columns.append([x, z, stream.tell(), len(packed), sha256(tile).hexdigest()])
            stream.write(packed)
        length = _write_metadata(stream, core, columns, doors, lamps)
        size = stream.tell()
        digest = _hash_prefix(stream, size)
        stream.seek(size)
        stream.write(TAIL.pack(length, digest))
    staged.replace(path)


@dataclass(frozen=True)
class Block:
    file: Path
    columns: dict
    doors: list
    lamps: int


def _check(path, core):
    with path.open('rb') as stream:
        end = stream.seek(0, 2) - TAIL.size
        if end <= 0:
            raise ValueError('地块缓存头不完整')
        stream.seek(end)
        length, expected = TAIL.unpack(stream.read(TAIL.size))
        if not (0 < length <= end) or _hash_prefix(stream, end) != expected:
            raise ValueError('地块缓存校验失败')
        stream.seek(end - length)
        metadata = stream.read(length)
    if metadata.startswith(COMPRESSED_META):
        decoder = decompressobj()
        metadata = decoder.decompress(metadata[len(COMPRESSED_META):])
        if not decoder.eof or decoder.unused_data:
            raise ValueError('地块压缩记录不完整')
    info = json.loads(metadata)
    if tuple(info['core']) != core:
        raise ValueError('地块缓存范围不一致')
    xmin, zmin, xmax, zmax = core
    columns = {}
    offset = 0
    for x, z, start, size, digest in info['columns']:
        key = x, z
        if not (xmin // 16 <= x <= (xmax - 1) // 16 and zmin // 16 <= z <= (zmax - 1) // 16
                and key not in columns and offset == start and size > 0 and len(digest) == 64):
            raise ValueError('地块缓存含重复区块柱或偏移异常')
        offset += size
        columns[key] = start, size, digest
    if offset != end - length:
        raise ValueError('地块缓存区块柱长度异常')
    for door in info['doors']:
        if not (xmin <= door['x'] < xmax and zmin <= door['z'] < zmax):
            raise ValueError('地块缓存入口越界')
        for key in ('interior', 'stairs', 'path'):
            door[key] = [tuple(cell) for cell in door[key]]
    return Block(path, columns, info['doors'], info['lamps'])


def load(path, core):
    try:
        return _check(path, core)
    except (OSError, ValueError, struct.error, KeyError, TypeError, CompressionError):
        return None


class CityTiles(TerrainTiles):
    def __init__(self, bounds, ground, level, blocks):
        super().__init__(bounds, ground.height_bytes, ground.material_bytes, level)
        self.ground = ground
        self.overlays = {}
        for block in blocks:
            for key, record in block.columns.items():
                if key in self.overlays:
                    raise ValueError(f'重复的街区柱 {key}')
                self.overlays[key] = block.file, *record
        self._files = OrderedDict()
        self._overlay = lru_cache(maxsize=128)(self._read_overlay)

    def close(self):
        self._overlay.cache_clear()
        for stream in self._files.values():
            stream.close()
        self._files.clear()
        self.overlays.clear()
        self.ground.close()

    def _read_overlay(self, key):
        file, start, length, _ = self.overlays[key]
        if file not in self._files:
            if len(self._files) == 16:
                self._files.popitem(last=False)[1].close()
            self._files[file] = file.open('rb')
        self._files.move_to_end(file)
        stream = self._files[file]
        stream.seek(start)
        tile = decompress(stream.read(length))
        if len(tile) != TILE_BYTES:
            raise ValueError(f'街区柱长度异常 {key}')
        return tile

    def __getitem__(self, key):
        return self._overlay(key) if key in self.overlays else super().__getitem__(key)

    def cell(self, x, y, z):
        key = x // 16, z // 16
        if key in self.overlays:
            return self._overlay(key)[((z % 16) * 16 + x % 16) * HEIGHT + y]
        return super().cell(x, y, z)

    def digest(self, key):
        record = self.overlays.get(key)
        return record[-1] if record else super().digest(key)

    def preview(self, shades, changed, get):
        return super().preview(shades, changed | self.overlays.keys(), get)
