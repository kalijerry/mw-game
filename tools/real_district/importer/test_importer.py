"""验证导入、检查失败与并发提交都只影响隔离存档。"""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import struct
from tempfile import TemporaryDirectory
from threading import Barrier
from unittest import TestCase
from unittest.mock import patch

from tools.real_district import importer
from tools.real_district.importer.bundle import digest, index
from tools.real_district.importer.checksum import native_checksum
from tools.real_district.importer import city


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

    def certify_world(self):
        self.result['files'] = index(self.source)
        self.write(self.evidence / 'result.json', self.result)
        self.seal()

    def build_city_pack(self):
        bounds = (-251, -1, 251, 1)
        grid = city.Grid(bounds)
        palette = ' '.join(city.BASE)
        records = ('record world.bounds -251,-1,251,1\nrecord world.city 1\n'
                   f'record world.city.palette {palette}\nnames 5\n' + '\n'.join(city.BASE) + '\n')
        meta = self.source / 'world.1.txt'
        data = meta.read_text(encoding='utf-8').replace('mw-world-save 4', 'mw-world-save 5')
        metadata = (data.split('names 1\n')[0] + records).encode()
        meta.write_bytes(metadata)
        (self.source / 'r.0.0.0.1.mwr').unlink()
        manifest = ('mw-save-manifest 4\ngen 1\nprev none\ntime_ms 0\nalgo fast64\n'
                    f'meta world.1.txt {len(metadata)} {native_checksum(metadata, 16)}\n').encode()
        (self.source / 'save.1.manifest').write_bytes(manifest + f'checksum {native_checksum(manifest, 16)}\n'.encode())
        sample = struct.pack('<16H', *[65 | 2 << 9] * 16)
        header = city.HORIZON_HEADER.pack(b'MWCITY01', grid.rx, grid.rz, grid.width, grid.depth, len(palette))
        horizon = bytearray((header + palette.encode()).ljust(city.PAGE, b'\0'))
        column = b'\x01\0' + bytes(city.PILLARS) + struct.pack('<HHB', 0x8003, 65, 2)
        for z in range(grid.rz, grid.rz + grid.depth):
            for x in range(grid.rx, grid.rx + grid.width):
                encoded = bytearray(city.REGION_HEADER.pack(b'MWC1', x, z))
                for i in range(64):
                    valid = grid.valid_column(x, z, i)
                    encoded.extend(city.INDEX.pack(city.INDEX_END, len(column)) if valid else bytes(8))
                    horizon.extend(sample if valid else bytes(city.CELL))
                encoded.extend(column)
                encoded.extend(int(native_checksum(encoded, 16), 16).to_bytes(8, 'little'))
                (self.source / f'city.{x}.{z}.mwc').write_bytes(encoded)
        (self.source / city.HORIZON).write_bytes(horizon)
        inputs = self.evidence / 'inputs.json'
        spec = json.loads(inputs.read_text(encoding='utf-8'))
        self.write(inputs, dict(spec, extent_m=[502, 2]))
        self.certify_world()

    def test_city_import_without_mwr_keeps_an_independent_copy(self):
        self.build_city_pack()
        saved = self.install()
        file = 'city.-2.-1.mwc'
        source = self.source / file
        self.assertEqual((saved / file).read_bytes(), source.read_bytes())
        self.assertFalse((saved / file).samefile(source))
        self.assertEqual((saved / city.HORIZON).read_bytes(), (self.source / city.HORIZON).read_bytes())
        self.assertEqual(self.install(), saved)

    def test_resealed_incomplete_city_columns_or_horizon_are_refused(self):
        self.build_city_pack()
        file = self.source / 'city.-2.-1.mwc'
        original = file.read_bytes()
        wrong = bytearray(original[:-8])
        city.INDEX.pack_into(wrong, city.REGION_HEADER.size + 56 * city.INDEX.size, 0, 0)
        wrong.extend(int(native_checksum(wrong, 16), 16).to_bytes(8, 'little'))
        file.write_bytes(wrong)
        self.certify_world()
        with self.assertRaisesRegex(ValueError, '缺少区块柱'):
            self.install()
        file.write_bytes(original)
        path = self.source / city.HORIZON
        horizon = path.read_bytes()
        contents = bytearray(horizon)
        contents[city.PAGE] = 64  # 第一页第一柱在真实边界外。
        path.write_bytes(contents)
        self.certify_world()
        with self.assertRaisesRegex(ValueError, '远景含越界'):
            self.install()
        path.write_bytes(horizon[:city.PAGE])
        self.certify_world()
        with self.assertRaisesRegex(ValueError, '远景'):
            self.install()
        self.assertFalse(self.worlds.exists())

    def test_resealed_city_region_still_needs_native_checksum(self):
        self.build_city_pack()
        path = self.source / 'city.-2.-1.mwc'
        data = bytearray(path.read_bytes())
        data[-1] ^= 1
        path.write_bytes(data)
        self.certify_world()
        with self.assertRaisesRegex(ValueError, '城市配方区域校验和不符'):
            self.install()
        self.assertFalse(self.worlds.exists())

    def test_old_save_cannot_claim_city_sidecar(self):
        (self.source / city.HORIZON).write_bytes(b'legacy-must-not-have-city')
        self.certify_world()
        with self.assertRaisesRegex(ValueError, '旧版原生世界'):
            self.install()
        self.assertFalse(self.worlds.exists())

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
