from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest import TestCase
from unittest.mock import patch

from tools.real_district.production import jobs, storage
from tools.real_district.studio import workflow as studio


class StudioTest(TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.program = self.root/'app.exe'
        self.program.touch()

    def project(self, center=(22.55,113.92), name='街区'):
        return studio.Project(self.root,self.program,self.program,'',False,center,name)

    def test_both_catalogs_and_ids(self):
        sites = studio.choices()
        self.assertEqual(len(sites),14)
        self.assertEqual(sites['cn_nantou'][0],'深圳南头古城')
        self.assertIn('gb',sites)

    def test_offline_and_invalid_never_fetch(self):
        for p in (self.project(),self.project((91,0)),self.project((0,float('nan'))),
                  self.project(name='../test'),self.project(name='非法\n输入')):
            with self.subTest(p=p), patch.object(studio,'fetch') as fetch:
                with self.assertRaises(ValueError):
                    studio.select_area(p.options(),p)
                fetch.assert_not_called()

    def test_coordinate_lock_is_separate_from_presets(self):
        p = self.project()
        args = p.options()
        with patch.object(studio,'tiles',return_value=[]), patch.object(
                studio,'fetch',return_value=dict(center=list(p.center),files=[])) as fetch:
            slug = studio.select_area(args,p)
            self.assertEqual(studio.select_area(args,p),slug)
            fetch.assert_called_once()
        self.assertTrue(jobs.current(args,slug)['automatic'])
        with self.assertRaises(ValueError):
            jobs.current(args,'cn')
        other = self.root/'corrections.json'
        args.heights = other
        storage.write(other,{'plot-00001':{'height_m':12}})
        self.assertIn('building_heights',jobs.current(args,slug))
        self.assertNotIn('building_heights',storage.read(args.selection))

    def test_static_route_or_no_height_record_is_not_enough(self):
        audit = self.root/'audit.json'
        storage.write(audit,dict(access=dict(steps=4)))
        with self.assertRaisesRegex(ValueError,'实走'):
            studio.gate(self.root)
        audit.write_text('{"walk":{"ok":true,"ticks":120}}',encoding='utf-8')
        with self.assertRaises(FileNotFoundError):
            studio.gate(self.root)
        storage.write(self.root/'height-report.json',dict(summary={'estimated':1},buildings=[{}]))
        self.assertEqual(studio.gate(self.root)[1]['estimated'],1)

    def test_unreviewed_images_never_import(self):
        for checks in ([],[True,True],[True,False,True],[True]*4):
            with self.assertRaisesRegex(ValueError,'逐一'):
                studio.finish(None,checks,self.root,None)
        self.assertFalse((self.root/'worlds').exists())

    def test_changed_image_is_not_accepted(self):
        folder = self.root/'v1'/'evidence'
        folder.mkdir(parents=True)
        storage.write(folder/'capture.json',dict(images=[dict(file='sample.png')]*3))
        img = folder/'sample.png'
        img.write_bytes(b'original')
        storage.seal(folder,'v1')
        review = studio.Review('cn',SimpleNamespace(),self.root,folder,storage.verified(folder,'v1'))
        self.assertEqual(len(review.images()),3)
        img.write_bytes(b'changed')
        with self.assertRaises(ValueError):
            review.images()
