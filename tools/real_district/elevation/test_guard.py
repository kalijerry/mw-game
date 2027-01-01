"""高度候选发布前按建筑标识对照已有入口。"""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from ..build.entrance_records import write_entrances
from ..production.storage import file_hash, read, write
from .guard import guard


class GuardTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = root = Path(temp.name)
        self.old = root / 'baseline.json'
        self.new = root / 'candidate.json'
        self.dest = root / 'verified'
        self.source = root / 'raw'
        self.correction = dict(footprint_sha256='roof', height_m=3.4, kind='estimate', reference='a')
        unchanged = dict(id='b', footprint_sha256='other', height_m=8, method='render_height')
        for index, manifest in enumerate((self.old, self.new)):
            folder = root / str(index)
            folder.mkdir()
            write(manifest, dict(sites=[dict(slug='fr', data=str(folder))]))
            building = dict(id='a', footprint_sha256='roof', method='footprint_width', height_m=9)
            if index:
                building.update(method='supplemental_override', height_m=3, evidence=self.correction)
            write(folder / 'height-report.json', dict(buildings=[building, unchanged]))
            write(folder / 'entrances.json', [dict(id='b' if index else 'a')])
        (self.source / 'evidence').mkdir(parents=True)
        self.file = self.source / 'evidence/fr.json'
        write(self.file, dict(a=self.correction, b={'reference': 'previous'}))
        row = dict(correction=self.correction, height_m=9, new_height_m=3)
        write(self.source / 'recheck.json', dict(baseline_sha256=file_hash(self.old),
                                                sites=dict(fr=dict(plots=dict(a=row)))))

    def check(self):
        return guard(self.old, self.new, self.source, self.dest)

    def test_swapped_entrances_same_count(self):
        self.assertEqual(self.check()['fr']['a']['reason'], 'lost_entrance')
        self.assertEqual(read(self.dest / 'evidence/fr.json'), {'b': {'reference': 'previous'}})
        self.assertIn('a', read(self.file))
        with self.assertRaises(FileExistsError):
            self.check()

    def test_keep_when_door_survives(self):
        path = self.root / '1/entrances.json'
        path.unlink()
        write(path, [dict(id='a')])
        self.assertEqual(self.check(), {})
        self.assertEqual(read(self.dest / 'evidence/fr.json'), read(self.file))

    def test_reads_compressed_candidate_against_legacy_baseline(self):
        folder = self.root / '1'
        (folder / 'entrances.json').unlink()
        write_entrances(folder, [dict(id='a')])
        self.assertEqual(self.check(), {})

    def test_incompatible_inputs_do_not_publish(self):
        for field, value in [('footprint_sha256', 'elsewhere'), ('reference', 'changed')]:
            with self.subTest(field=field):
                self.file.unlink()
                write(self.file, dict(a={**self.correction, field: value}))
                with self.assertRaises(ValueError):
                    self.check()
                self.assertFalse(self.dest.exists())

    def test_reject_mixed_batches(self):
        self.old.write_bytes(self.old.read_bytes() + b' ')
        with self.assertRaises(ValueError):
            self.check()
        self.assertFalse(self.dest.exists())
