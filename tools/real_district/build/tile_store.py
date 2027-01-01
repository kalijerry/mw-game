"""体素柱由地表重建，只有改过且移出热缓存的柱需要临时文件。"""
from collections import OrderedDict
from collections.abc import MutableMapping
from hashlib import sha256
from tempfile import TemporaryFile
from zlib import compress, decompress


class TileStore(MutableMapping):
    def __init__(self, source, *, scratch=None, capacity=512, compressed_limit=32 * 1024 * 1024):
        if capacity < 1:
            raise ValueError('体素柱缓存至少需要一个位置')
        self.source = source
        self.scratch = scratch
        self.capacity = capacity
        self._hot = OrderedDict()
        self._dirty = set()
        self._saved = {}
        self._compressed = OrderedDict()
        self._compressed_size = 0
        self._compressed_limit = compressed_limit
        self._removed = set()
        self._extra = set()
        self._hashes = {}
        self._file = None
        self._last_key = self._last_tile = None
        self._last_edit = False

    def close(self):
        if self._file is not None:
            self._file.close()
        self._hot.clear()
        self._compressed.clear()
        self._last_key = self._last_tile = None
        self._last_edit = False
        close = getattr(self.source, 'close', None)
        if close is not None:
            close()

    def changed(self):
        return self._dirty | self._saved.keys() | self._compressed.keys() | self._removed

    def __len__(self):
        return len(self.source) + len(self._extra) - len(self._removed)

    def __iter__(self):
        yield from (key for key in self.source if key not in self._removed)
        yield from self._extra

    def __contains__(self, key):
        return key not in self._removed and (key in self.source or key in self._extra)

    def _spill(self, key, tile):
        data = compress(tile, 1)
        if len(data) > self._compressed_limit:
            self._save(key, data)
            self._forget_compressed(key)
        else:
            self._forget_compressed(key)
            while self._compressed_size + len(data) > self._compressed_limit:
                first = next(iter(self._compressed))
                self._save(first, self._compressed[first])
                self._forget_compressed(first)
            self._compressed[key] = data
            self._compressed_size += len(data)
        self._dirty.remove(key)

    def _forget_compressed(self, key):
        self._compressed_size -= len(self._compressed.pop(key, b''))

    def _save(self, key, data):
        if self._file is None:
            self._file = TemporaryFile(dir=self.scratch, prefix='district-tiles-')
        start, _, capacity = self._saved.get(key, (0, 0, 0))
        if len(data) > capacity:
            capacity = 1 << (len(data) - 1).bit_length()
            start = self._file.seek(0, 2)
            self._file.truncate(start + capacity)
        self._file.seek(start)
        self._file.write(data)
        self._saved[key] = start, len(data), capacity

    def _cache(self, key, tile):
        if key not in self._hot and len(self._hot) >= self.capacity:
            first = next(iter(self._hot))
            if first in self._dirty:
                self._spill(first, self._hot[first])
            self._hot.popitem(last=False)
        self._hot[key] = tile
        self._hot.move_to_end(key)
        self._last_key, self._last_tile = key, tile
        self._last_edit = False
        return tile

    def _read(self, key):
        if key == self._last_key:
            return self._last_tile
        if key in self._hot:
            return self._cache(key, self._hot[key])
        if key in self._compressed:
            self._compressed.move_to_end(key)
            return self._cache(key, decompress(self._compressed[key]))
        if key in self._saved:
            start, length, _ = self._saved[key]
            self._file.seek(start)
            return self._cache(key, decompress(self._file.read(length)))
        if key in self:
            return self._cache(key, self.source[key])
        raise KeyError(key)

    def __getitem__(self, key):
        # 写入通过整体赋值或 paint，外部视图在淘汰后仍是同一份快照。
        if self._modified(key):
            return bytes(self._read(key))
        if key in self:
            return self.source[key]
        raise KeyError(key)

    def __setitem__(self, key, tile):
        if len(tile) != self.source.tile_bytes:
            raise ValueError('体素柱长度异常')
        self._cache(key, bytes(tile))
        self._mark(key)

    def __delitem__(self, key):
        if key not in self:
            raise KeyError(key)
        self._hot.pop(key, None)
        self._saved.pop(key, None)
        self._forget_compressed(key)
        self._dirty.discard(key)
        self._hashes.pop(key, None)
        if key == self._last_key:
            self._last_key = self._last_tile = None
            self._last_edit = False
        if key in self.source:
            self._removed.add(key)
        else:
            self._extra.remove(key)

    def _mark(self, key):
        self._removed.discard(key)
        if key not in self.source:
            self._extra.add(key)
        self._dirty.add(key)
        self._hashes.pop(key, None)

    def _edit(self, key):
        if key == self._last_key and self._last_edit:
            return self._last_tile
        tile = self._read(key) if key in self else bytes(self.source.tile_bytes)
        if not isinstance(tile, bytearray):
            tile = self._cache(key, bytearray(tile))
        if key not in self._dirty:
            self._mark(key)
        else:
            self._hashes.pop(key, None)
        self._last_edit = True
        return tile

    def _modified(self, key):
        return key in self._dirty or key in self._compressed or key in self._saved

    def cell(self, x, y, z, height):
        key = x // 16, z // 16
        if key == self._last_key:
            return self._last_tile[((z % 16) * 16 + x % 16) * height + y]
        if self._modified(key):
            return self._read(key)[((z % 16) * 16 + x % 16) * height + y]
        if key in self._removed:
            return 0
        return self.source.cell(x, y, z)

    def preview(self, shades):
        return self.source.preview(shades, self.changed(), self.get)

    def hashes(self):
        self._last_edit = False
        for key in sorted(self):
            if key not in self._hashes:
                self._hashes[key] = (sha256(self._read(key)).hexdigest() if self._modified(key)
                                     else self.source.digest(key))
            yield key, self._hashes[key]
