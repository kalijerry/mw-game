import gzip
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch

from .. import entrance_records as records


class EntranceRecordsTest(TestCase):
    def test_deterministic_gzip_and_old_array_across_read_boundaries(self):
        value = [dict(id='地块 {A}', name='"\\{', path=[[1, 2]] * 100),
                 dict(id='^"', meta={'string': '\\"}\\\\四', 'array': [{'far': ['}']}]}), {}]
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            old = folder / 'old'
            new = folder / 'new'
            other = folder / 'other'
            for place in (old, new, other):
                place.mkdir()
            (old / records.LEGACY).write_text(json.dumps(value, indent=2), encoding='utf-8-sig')
            zipped = records.write_entrances(new, value)
            self.assertEqual(zipped.read_bytes(), records.write_entrances(other, iter(value)).read_bytes())
            with gzip.open(zipped, 'rt', encoding='utf-8') as stream:
                self.assertEqual(json.load(stream), value)
            for size in (1, 2, 7, 64 * 1024):
                with self.subTest(size=size), patch.object(records, '_CHUNK', size):
                    self.assertEqual(list(records.iter_entrances(old)), value)
                    self.assertEqual(list(records.iter_entrances(new)), value)

    def test_incomplete_or_invalid_data_cannot_use_old_file_as_fallback(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            legacy = folder / records.LEGACY
            for invalid in ('{}', '[', '[{"id":"x"},]', '[{"id":"x"}]{}', '[{"a":}]'):
                legacy.write_text(invalid, encoding='utf-8')
                with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                    list(records.iter_entrances(folder))
            legacy.write_text('[]', encoding='utf-8')
            packed = folder / records.COMPRESSED
            packed.write_bytes(gzip.compress(b'[{"id":"x"}]')[:-1])
            with self.assertRaises(EOFError):
                list(records.iter_entrances(folder))

    def test_existing_record_is_never_overwritten(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            packed = records.write_entrances(folder, [])
            previous = packed.read_bytes()
            with self.assertRaises(FileExistsError):
                records.write_entrances(folder, [{'id': 'later'}])
            self.assertEqual(packed.read_bytes(), previous)

            def failure():
                yield {'id': 'first'}
                raise RuntimeError('generation failed')

            packed.unlink()
            with self.assertRaises(RuntimeError):
                records.write_entrances(folder, failure())
            self.assertFalse(packed.exists())
