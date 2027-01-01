from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest import TestCase
from unittest.mock import patch

from tools.real_district.production import checks, jobs, storage
from tools.real_district.production.catalog import load
from tools.real_district.production.profile import generate
from tools.real_district.build.world import World


class ProductionTest(TestCase):
    def setUp(self):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)

    def test_bad_path_duplicate_and_unknown(self):
        for path in ('../old', 'new/scene', 'US', 'cn__x', '', 'cn_../city'):
            with self.assertRaises(ValueError):
                storage.code(path)
        file = self.root / 'batch.json'
        storage.write(file, ['hk_test', 'hk_test'])
        with self.assertRaises(ValueError):
            storage.batch(file)
        self.assertFalse(jobs.task(SimpleNamespace(command='build'), 'mx_unknown')['ok'])

    def test_failed_stage_never_committed_and_retry(self):
        target = self.root / 'data'
        with self.assertRaises(ValueError):
            with storage.publish(target) as tmp:
                tmp.mkdir()
                raise ValueError()
        self.assertFalse(target.exists())
        with storage.publish(target) as tmp:
            tmp.mkdir()
            storage.write(tmp/'example.json', [1])
            storage.seal(tmp, 'v1')
        self.assertTrue(storage.has_stage(target, 'v1'))
        with self.assertRaises(FileExistsError):
            with storage.publish(target):
                self.fail('覆盖旧版')
        with self.assertRaises(ValueError):
            storage.verified(target, 'v2')
        (target/'example.json').write_text('2')
        with self.assertRaises(ValueError):
            storage.verified(target, 'v1')

    def test_reservation_must_still_match(self):
        row = dict(id='plot', ring=[[0,0],[8,0],[8,8],[0,8]], holes=[])
        data = dict(buildings=[row])
        with self.assertRaisesRegex(ValueError, '位置'):
            generate(data, None, dict(reserve={'plot':[4, 9]}))
        with self.assertRaisesRegex(ValueError, '缺失'):
            generate(data, None, dict(reserve={'other':[4, 4]}))

    def test_elevated_stays_separate(self):
        data = dict(roads=[dict(bridge=True, kind='road'), dict(bridge=False, kind='walk')], buildings=[])
        with patch('tools.real_district.production.profile.make') as make:
            generate(data, None, dict(elevated=True, gain=1))
        self.assertEqual(make.call_args.args[0]['roads'], data['roads'][1:])
        self.assertEqual(len(data['roads']), 2)

    def test_approval_tied_to_immutable_picture_set(self):
        (self.root/'evidence').mkdir()
        storage.write(self.root/'evidence/capture.json', ['one'])
        storage.seal(self.root/'evidence', 'set')
        args = SimpleNamespace(decisions={'cn':'stale'}, note='review')
        with patch.object(jobs, 'shots_id', return_value=(None, self.root, 'set')):
            with self.assertRaises(ValueError):
                jobs.approve(args, 'cn', {})
            with self.assertRaises(FileNotFoundError):
                jobs.accepted(args, 'cn')
            args.decisions['cn'] = storage.verified(self.root/'evidence', 'set')
            jobs.approve(args, 'cn', {})
            self.assertEqual(jobs.accepted(args, 'cn')[2]['token'], args.decisions['cn'])
            (self.root/'evidence/capture.json').write_text('[]')
            with self.assertRaises(ValueError):
                jobs.accepted(args, 'cn')

    def test_door_and_night_camera_clearance(self):
        world = World()
        world.paint(0, 0, 63, 63, 'stone')
        world.paint(1, 0, 63, 63, 'stone')
        door = dict(id='shop', x=0, y=64, z=0, dx=-1, dz=0)
        views = dict.fromkeys(('street','above','night'), [0,65,0,0,0])
        info = dict(views=views, report=dict(count=1))
        checks.gate(None, info, world, [door], ['shop'], True)
        world.paint(1, 0, 65, 65, 'stone')
        with self.assertRaisesRegex(ValueError, '阻断'):
            checks.gate(None, info, world, [door], ['shop'], True)
        views['night'] = [1,65,0,0,0]
        with self.assertRaisesRegex(ValueError, '镜头'):
            checks.gate(None, info, world, [door], ['shop'], True)

    def test_existing_city_keeps_existing_lock(self):
        self.assertIn('files', load('gb'))
