"""验证导入、检查失败与并发提交都只影响隔离存档。"""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Barrier
from unittest import TestCase
from unittest.mock import patch

from tools.real_district import importer
from tools.real_district.importer.bundle import digest, index
from tools.real_district.importer.checksum import native_checksum


class ImportTest(TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.package = self.root / 'pack'
        self.save = self.root / 'saves'
        self.worlds = self.save / 'worlds'
        self.source = self.package / 'player/worlds/district-cn_test'
        self.source.mkdir(parents=True)
        self.evidence = self.package / 'evidence/cn_test'
        self.evidence.mkdir(parents=True)
        self.build_pack()

    @staticmethod
    def write(path, value):
        path.write_text(json.dumps(value, ensure_ascii=False), encoding='utf-8')

    def seal(self):
        (self.package / 'seal.json').unlink(missing_ok=True)
        self.write(self.package / 'seal.json', dict(key=digest(self.release), files=index(self.package)))

    def test_resealed_selection_cannot_enlarge_a_fixed_world(self):
        source = self.evidence/'inputs.json'
        spec = json.loads(source.read_text('utf-8'))
        spec['extent_m'] = [1200,720]
        self.write(source,spec)
        self.seal()
        with self.assertRaisesRegex(ValueError,'边界'):
            importer.install(self.package,self.save,'cn_test')
        self.assertFalse(self.worlds.exists())

    def build_pack(self, region_data=b'native-region'):
        version, game, token = '1' * 64, '2' * 64, '3' * 64
        name = 'CN 测试街区'
        spawn = [0, 65, 0]
        metadata = (f'mw-world-save 4\nseed 1\nspawn 0 65 0\nrecord local_host 1\n'
                    f'record overrides \nrecord district.version {version}\nrecord world.name {name}\n'
                    'names 1\nbase:air\n').encode()
        (self.source / 'world.txt').write_bytes(b'mw-world-save 2\nlayout manifest\n')
        (self.source / 'SOURCE.txt').write_text('CN 测试数据说明', encoding='utf-8')
        (self.source / 'world.1.txt').write_bytes(metadata)
        (self.source / 'r.0.0.0.1.mwr').write_bytes(region_data)
        body = ('mw-save-manifest 4\ngen 1\nprev none\ntime_ms 0\nalgo fast64\n'
                f'meta world.1.txt {len(metadata)} {native_checksum(metadata, 16)}\n'
                f'region 0 0 0 r.0.0.0.1.mwr {len(region_data)} {native_checksum(region_data, 16)}\n').encode()
        (self.source / 'save.1.manifest').write_bytes(body + f'checksum {native_checksum(body, 16)}\n'.encode())
        views, images = {}, []
        for pose, hour in (('street', 12), ('above', 12), ('night', 0)):
            views[pose] = [0, 1, 2, 30, 0]
            file = f'district-{pose}-{hour:02}.png'
            content = pose.encode()
            (self.evidence / file).write_bytes(content)
            images.append(dict(pose=pose, hour=hour, file=file, sha256=sha256(content).hexdigest()))
        access = dict(steps=2)
        self.result = dict(name=name, version=version, files=index(self.source), spawn=spawn,
                           access=access, views=views)
        self.write(self.evidence / 'result.json', self.result)
        self.write(self.evidence / 'review.json', dict(slug='cn_test', token=token, note='测试复核'))
        self.write(self.evidence / 'capture.json', dict(views=views, images=images, game=game, tier='high'))
        self.write(self.evidence / 'audit.json', dict(readback=[spawn, [1, 1, 1], [2, 1, 1]],
                   access=access, version=version, clear_entries=1))
        tiles = [dict(file=f'1-0-0.{ext}', url=f'https://example.invalid/{ext}', size=2, sha256='4' * 64)
                 for ext in ('pbf', 'png')]
        self.write(self.evidence / 'inputs.json', dict(schema=1, slug='cn_test', name=name,
                   center=[22, 113], files=tiles))
        self.release = {'cn_test': dict(name=name, game=game, review=token, tier='high', version=version,
                                        clear_entries=1, steps=2)}
        self.write(self.package / 'release.json', self.release)
        self.seal()

    def install(self):
        return importer.install(self.package, self.save, 'cn_test')

    def test_same_content_after_rename_and_new_content_gets_a_new_world(self):
        original = self.install()
        (original / 'world.txt').write_bytes(b'played')
        renamed = original.rename(self.worlds / 'my-world')
        self.assertEqual(self.install(), renamed)
        self.build_pack(b'new native region with the same base version')
        self.assertNotEqual(self.install(), renamed)
        self.assertEqual((renamed / 'world.txt').read_bytes(), b'played')
        self.assertEqual(len(list(self.worlds.iterdir())), 2)

    def test_occupied_destination_allocates_next_name(self):
        dest = self.worlds / f"district-cn_test-{digest(self.result['files'])[:16]}"
        dest.mkdir(parents=True)
        self.assertEqual(self.install(), dest.with_name(dest.name + '-2'))
        self.assertTrue(dest.is_dir())
        dest.rmdir()
        self.assertEqual(self.install(), dest.with_name(dest.name + '-2'))

    def test_missing_or_extra_package_content_prevents_writing(self):
        extra = self.package / 'extra.txt'
        extra.touch()
        with self.assertRaisesRegex(ValueError, '封存包'):
            self.install()
        extra.unlink()
        (self.source / 'world.txt').unlink()
        with self.assertRaisesRegex(ValueError, '封存包'):
            self.install()
        self.assertFalse(self.save.exists())

    def test_resealed_wrong_source_or_native_region_prevents_writing(self):
        review = self.evidence / 'review.json'
        self.write(review, dict(slug='cn_other', token='3' * 64, note='其他街区'))
        self.seal()
        with self.assertRaisesRegex(ValueError, '复核记录'):
            self.install()
        self.build_pack()
        (self.source / 'r.0.0.0.1.mwr').write_bytes(b'invalid-region')
        self.result['files'] = index(self.source)
        self.write(self.evidence / 'result.json', self.result)
        self.seal()
        with self.assertRaisesRegex(ValueError, '原生文件大小或校验和'):
            self.install()
        self.assertFalse(self.save.exists())

    def test_linked_package_file_is_rejected(self):
        outside = self.root / 'outside.txt'
        outside.write_bytes(b'outside')
        os.link(outside, self.package / 'link.txt')
        with self.assertRaisesRegex(ValueError, '不接受链接'):
            self.install()
        self.assertFalse(self.save.exists())

    def test_copy_failure_never_exposes_staged_world(self):
        def interrupted(source, files, target, receipt):
            self.assertFalse(target.is_relative_to(self.worlds))
            target.mkdir()
            (target / 'world.txt').touch()
            self.assertEqual(list(self.worlds.iterdir()), [])
            raise OSError('copy interrupted')

        with patch.object(importer, '_copy_world', side_effect=interrupted):
            with self.assertRaisesRegex(OSError, 'copy interrupted'):
                self.install()
        self.assertEqual(list(self.save.iterdir()), [self.worlds])

    def test_two_parallel_imports_leave_one_world(self):
        barrier = Barrier(2, timeout=15)
        copy_world = importer._copy_world

        def copy_then_wait(*args):
            copy_world(*args)
            barrier.wait()

        with patch.object(importer, '_copy_world', side_effect=copy_then_wait):
            with ThreadPoolExecutor(2) as pool:
                results = list(pool.map(lambda _: self.install(), range(2)))
        self.assertEqual(results[0], results[1])
        self.assertEqual(list(self.worlds.iterdir()), [results[0]])

    def test_client_environment_base_override_and_disabled_saves(self):
        game = self.root / 'client' / 'mw-game.exe'
        with patch.dict(os.environ, {'LOCALAPPDATA': str(self.root)}, clear=True):
            self.assertEqual(importer.default_save_dir(game), self.root / 'mw-game')
            with patch.dict(os.environ, {'MW_SAVE_DIR': 'profile'}):
                self.assertEqual(importer.default_save_dir(game), game.parent / 'profile')
            with patch.dict(os.environ, {'MW_NO_SAVE': '1'}):
                with self.assertRaisesRegex(ValueError, 'MW_NO_SAVE'):
                    importer.default_save_dir(game)
