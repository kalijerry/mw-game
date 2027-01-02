"""公开导出的来源、压缩包与发布边界。"""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch
from zipfile import ZipFile

from tools.real_district.production.storage import file_hash
from tools.real_district.regions.acquire import RELIEF
from tools.real_district.studio.workflow import export_map
from tools.real_district.publication.archive import pack, portable_world
from tools.real_district.publication.release import inspect, release
from tools.real_district.publication.rights import RELIEF as TERMS, VECTOR, audit, identify, notices


class PublicationTest(TestCase):
    def test_only_share_regions_with_this_base(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            name = 'r.0.0.0.2.mwr'
            (root/'world').mkdir()
            (root/'base').mkdir()
            base = root/'base'/name
            base.write_bytes(b'base')
            (root/'world'/name).hardlink_to(base)
            dest = portable_world(root, [name], root/'copy')
            self.assertEqual((dest/name).read_bytes(), b'base')
            self.assertFalse((dest/name).samefile(base))
            (root/'other').hardlink_to(base)
            with self.assertRaises(ValueError):
                portable_world(root, [name], root/'extra')
            base.unlink()
            base.write_bytes(b'unrelated')
            with self.assertRaises(ValueError):
                portable_world(root, [name], root/'unrelated')
            with self.assertRaises(ValueError):
                portable_world(root, ['../other'], root/'unsafe')

    def test_requires_three_images(self):
        with self.assertRaises(ValueError):
            export_map(None, (True, False, True), lambda *_: None)

    def test_only_verified_providers(self):
        url = RELIEF.format(z=13, x=1, y=2)
        row = dict(file='13-1-2.png', url=url, size=3, sha256=sha256(b'abc').hexdigest())
        for data, header, ok in ((b'abc', 'eudem/one.tif, uk_lidar/two.tif', True),
                                 (b'abc', 'ned13/one.tif, gmted/two.tif', True),
                                 (b'abc', 'other/unknown.tif', False),
                                 (b'abc', '', False), (b'xyz', 'eudem/test.tif', False)):
            response = BytesIO(data)
            response.geturl = lambda: url
            response.headers = {'X-Amz-Meta-X-Imagery-Sources': header}
            with self.subTest(header=header):
                with patch('tools.real_district.publication.rights.urlopen', return_value=response):
                    if ok:
                        self.assertEqual(len(identify(row)[1]), 2)
                    else:
                        with self.assertRaises(ValueError):
                            identify(row)

    def test_unrecognized_inputs_never_fetched(self):
        with patch('tools.real_district.publication.rights.urlopen') as req:
            for extra in ({'building_heights': {}}, {'supplemental_heights': {}},
                          {'center': [0, 0], 'files': [{'url': 'unexpected'}]}):
                with self.assertRaises(ValueError):
                    audit(extra, lambda *_: None)
            req.assert_not_called()

    def test_archive_and_upload(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            docs = root/'docs'
            rebuild = docs/'rebuild'
            rebuild.mkdir(parents=True)
            source = notices(docs, dict(layers={**VECTOR, 'eudem': TERMS['eudem']},
                                         terrain_sources={'t': ['eudem/one.tif']}, review='a'*64))
            self.assertIn(b'EU-DEM', source)
            self.assertNotIn(b'Environment Agency', source)
            for p in (docs, rebuild):
                (p/'SOURCE.txt').write_bytes(source)
            (docs/'README.txt').write_text('demo')
            for key in ('inputs.json', 'generation.json', 'patch.json', 'features.json', 'terrain.npy'):
                (rebuild/key).write_bytes(b'{}')
            (root/'world.txt').write_bytes(b'world')
            (root/'private.log').write_bytes(b'private')
            files = {'world.txt': file_hash(root/'world.txt'), 'SOURCE.txt': 'old'}
            archive = root/'candidate.zip'
            pack(archive, root, files, docs, 'district-gb-aaaaaaaaaaaa', lambda *_: None)
            archive.with_suffix('.zip.sha256').write_text(file_hash(archive)+'  candidate.zip')
            with patch('tools.real_district.publication.release.subprocess.run') as runner:
                release(archive, 'gb-demo')
                runner.assert_not_called()
                release(archive, 'gb-demo', upload=True)
                args = runner.call_args.args[0]
                self.assertEqual(args[:4], ['gh', 'release', 'upload', 'map-districts'])
                self.assertNotIn('--clobber', args)
            with ZipFile(archive, 'a') as z:
                self.assertNotIn('private.log', z.namelist())
                z.writestr('../extra', b'no')
            with self.assertRaises(ValueError):
                inspect(archive)
            with self.assertRaises(ValueError):
                release(archive, 'gb-demo')
