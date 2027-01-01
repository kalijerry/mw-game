from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest import TestCase
from unittest.mock import patch

from PIL import Image

from tools.real_district import workshop
from tools.real_district.production import delivery, jobs, storage


class DeliveryTest(TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.data = self.root/'data'
        self.shots = self.root/'tag'/'evidence'
        self.shots.mkdir(parents=True)
        (self.data/'world').mkdir(parents=True)
        (self.data/'world'/'world.txt').write_bytes(b'test')
        (self.data/'world'/'SOURCE.txt').write_bytes(b'test')
        storage.write(self.data/'inputs.json', {})
        storage.write(self.data/'base-info.json', dict(footprints=3, estimated=1))
        storage.write(self.data/'audit.json', dict(readback=[[0,1,0],[1,1,1],[2,1,1]],
                                                  clear_entries=1, access=dict(steps=2)))
        storage.write(self.data/'result.json', dict(files=storage.index(self.data/'world'),
                    name='A<B', version='base', spawn=[0,1,0], access=dict(steps=2), edits=4))
        images = []
        for pose, hour in [('street',12), ('above',12), ('night',0)]:
            path = self.shots/(pose+'.png')
            path.write_bytes(pose.encode())
            images.append(dict(pose=pose, hour=hour, file=path.name,
                               deviation=20, sha256=storage.file_hash(path)))
        storage.write(self.shots/'capture.json', dict(game='build', tier='high', images=images,
                                                    views=dict(street=[1,2,3,0,0])))
        storage.seal(self.shots, 'tag')
        self.token = storage.verified(self.shots, 'tag')
        self.args = SimpleNamespace(output=self.root/'play', work=self.root/'work',
                                    game=self.root/'client.exe')

    def test_incomplete_bundle_does_not_publish(self):
        with patch.object(delivery, 'accepted', side_effect=[(self.data, self.shots, {}), ValueError('旧版')]):
            with self.assertRaisesRegex(SystemExit, 'gb'):
                delivery.deliver(self.args, ['cn', 'gb'])
        self.assertFalse(self.args.output.exists())

    def test_source_and_play_are_independent(self):
        reviewed = self.data, self.shots, dict(token=self.token)
        with patch.object(delivery, 'accepted', return_value=reviewed):
            delivery.deliver(self.args, ['cn'])
            with self.assertRaises(FileExistsError):
                delivery.deliver(self.args, ['cn'])
        out = self.args.output
        storage.verified(out, storage.digest(storage.read(out/'release.json')))
        page = (out/'index.html').read_text(encoding='utf-8')
        self.assertEqual(page.count('<img '), 3)
        self.assertIn('A&lt;B', page)
        (out/'player/worlds/district-cn/world.txt').write_bytes(b'played')
        self.assertEqual((self.data/'world/world.txt').read_bytes(), b'test')

    def test_review_can_show_both_success_and_failure(self):
        info = dict(data=self.data, evidence=self.shots, review_token=self.token)
        page = self.root/'review.html'
        workshop.review_page(page, ['cn','gb'], dict(cn=info, gb=dict(error='<error>')))
        html = page.read_text(encoding='utf-8')
        self.assertIn('&lt;error&gt;', html)
        self.assertEqual(html.count('type="checkbox"'), 3)
        self.assertIn(self.token, html)
        with self.assertRaises(FileExistsError):
            workshop.review_page(page, ['cn'], dict(cn=info))
        info['review_token'] = 'stale'
        with self.assertRaises(ValueError):
            workshop.panel('cn', info)

    def test_reject_blank_and_duplicate_views(self):
        schedule = [('street',12), ('above',12), ('night',0)]
        image = Image.new('L', (1920,1080))
        image.save(self.root/'district-street-12.png')
        with self.assertRaisesRegex(ValueError, '空白'):
            jobs.inspect_images(self.root, schedule)
        image.paste(255, (0,0,960,1080))
        for name, hour in schedule:
            image.save(self.root/f'district-{name}-{hour:02d}.png')
        with self.assertRaisesRegex(ValueError, '重复'):
            jobs.inspect_images(self.root, schedule)
