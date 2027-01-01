from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest import TestCase

from . import city_cache


class CityRecordsTest(TestCase):
    def test_reads_legacy_and_compacts_new_metadata_with_same_entrance(self):
        core = (-16, -16, 16, 16)
        door = dict(id='入口', x=0, z=-1, interior=[(5, 4)] * 1000, stairs=[(1, 3)], path=[])
        raw = json.dumps(dict(core=core, columns=[], doors=[door], lamps=7)).encode()
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            old, new, staged = (root / name for name in ('old.block', 'new.block', 'write.block'))
            old.write_bytes(raw + city_cache.TAIL.pack(len(raw), sha256(raw).digest()))
            city_cache.save(new, staged, core, SimpleNamespace(tiles=SimpleNamespace(changed=set)), [door], 7)
            self.assertLess(new.stat().st_size, old.stat().st_size // 4)
            self.assertTrue(new.read_bytes().startswith(city_cache.COMPRESSED_META))
            previous, current = (city_cache.load(path, core) for path in (old, new))
            self.assertEqual((previous.columns, previous.doors, previous.lamps),
                             (current.columns, current.doors, current.lamps))
            self.assertEqual(current.doors, [door])
            self.assertIsNone(city_cache.load(new, (0, 0, 1, 1)))

            encoded = new.read_bytes()
            new.write_bytes(encoded[:-1])
            self.assertIsNone(city_cache.load(new, core))
            invalid = city_cache.COMPRESSED_META + b'not a deflate stream'
            new.write_bytes(invalid + city_cache.TAIL.pack(len(invalid), sha256(invalid).digest()))
            self.assertIsNone(city_cache.load(new, core))

    def test_tiny_cache_uses_plain_metadata(self):
        core = (0, 0, 16, 16)
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            path = root / 'empty.block'
            city_cache.save(path, root / 'write.block', core,
                            SimpleNamespace(tiles=SimpleNamespace(changed=set)), [], 0)
            self.assertTrue(path.read_bytes().startswith(b'{'))
            self.assertEqual(city_cache.load(path, core).doors, [])
