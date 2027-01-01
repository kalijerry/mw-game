from hashlib import sha256
from pathlib import Path
from shutil import copytree
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch

from ..stage_storage import deduplicate_worlds


class StageStorageTest(TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.stage = Path(temp.name) / 'stage'
        self.base, self.world = (self.stage / name for name in ('base', 'world'))
        for folder in (self.base, self.world):
            folder.mkdir(parents=True)
            (folder / 'world.txt').write_bytes(b'mw-world-save 2\nlayout manifest\n')
        self.hashes = {}

    def pair(self, name, base, world):
        (self.base / name).write_bytes(base)
        (self.world / name).write_bytes(world)
        self.hashes[name] = sha256(world).hexdigest()

    def test_only_identical_native_resources_are_shared_and_export_stays_independent(self):
        regions = ('r.-1.0.2.5.mwr', 'city.-4.7.mwc')
        mutable = ('r.-1.0.2.6.mwd', 'save.5.manifest', 'regions.mwr', 'player.bin')
        for name in (*regions, *mutable):
            self.pair(name, b'contents', b'contents')
        changed = 'r.1.0.2.5.mwr'
        self.pair(changed, b'old', b'new')
        self.assertEqual(deduplicate_worlds(self.stage, self.hashes), (2, 16))
        for name in regions:
            self.assertTrue((self.base / name).samefile(self.world / name))
        for name in (*mutable, changed):
            self.assertFalse((self.base / name).samefile(self.world / name))
        self.assertEqual(deduplicate_worlds(self.stage, self.hashes), (0, 0))
        exported = self.stage.parent / 'playable'
        copytree(self.world, exported)
        for name in regions:
            self.assertFalse((exported / name).samefile(self.world / name))
            (exported / name).write_bytes(b'player edit')
            self.assertEqual((self.base / name).read_bytes(), b'contents')

    def test_unsupported_filesystem_and_changed_digest_leave_contents(self):
        name = 'city.0.1.mwc'
        self.pair(name, b'original', b'original')
        with patch('tools.real_district.build.stage_storage.os.link', side_effect=OSError('no links')):
            self.assertEqual(deduplicate_worlds(self.stage, self.hashes), (0, 0))
        self.assertEqual((self.world / name).read_bytes(), b'original')
        (self.base / name).write_bytes(b'different')
        self.assertEqual(deduplicate_worlds(self.stage, self.hashes), (0, 0))
        self.assertFalse((self.base / name).samefile(self.world / name))
        self.assertEqual(list(self.stage.glob('.region-links-*')), [])

    def test_old_and_sealed_stages_are_left_untouched(self):
        self.pair('r.0.0.0.1.mwr', b'original', b'original')
        (self.base / 'world.txt').write_bytes(b'legacy')
        self.assertEqual(deduplicate_worlds(self.stage, self.hashes), (0, 0))
        (self.stage / 'seal.json').write_text('{}', encoding='utf-8')
        with self.assertRaises(ValueError):
            deduplicate_worlds(self.stage, self.hashes)
