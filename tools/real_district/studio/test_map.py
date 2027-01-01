from dataclasses import replace
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch
from zipfile import ZipFile

from ..production import jobs, storage
from . import places, workflow
from .viewport import Area, View


class Selection(TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.view = View((25.0561,121.51),17,(850,580))

    def test_zoom_keeps_pivot_and_pan_preserves_area(self):
        pivot = 273,421
        before = self.view.geo(pivot)
        after = self.view.scale(1,pivot)
        for n,m in zip(after.geo(pivot),before):
            self.assertAlmostEqual(n,m)
        x,y = after.pan(-120,50).pixel(before)
        self.assertAlmostEqual(x,153)
        self.assertAlmostEqual(y,471)

    def test_draw_in_reverse_and_move(self):
        area = Area(self.view.center,(320,240))
        x,y,a,b = self.view.bounds(area)
        moved = self.view.drag((a,b),(x,y),area)
        self.assertEqual(moved.extent,area.extent)
        self.assertEqual(self.view.drag((85,112),(85,112),moved).extent,area.extent)
        self.assertTrue(self.view.drag((0,0),(800,250),area).valid)
        self.assertTrue(self.view.scale(-3,(0,0)).drag((0,0),(800,250),area).valid)
        wide = self.view.scale(-5,(0,0)).drag((0,0),(800,250),area)
        self.assertGreater(wide.extent[0],16_384)
        self.assertTrue(wide.valid)
        self.assertFalse(self.view.drag((10,20),(10,150),area).valid)

    def test_name_search_does_not_send_query(self):
        archive = BytesIO()
        fields = ['1','Paris','Paris','巴黎,París','48.85','2.35','P','PPLC','FR']+['']*5+['2000']
        with ZipFile(archive,'w') as z:
            z.writestr('cities15000.txt','\t'.join(fields))
        (self.root/'cities15000.zip').write_bytes(archive.getvalue())
        with patch.object(places,'urlopen') as request:
            sites = {'fr': ('巴黎预设',(48,2))}
            results = places.results('巴黎',sites,self.root,True)
            self.assertEqual(results[0][2],'fr')
            self.assertEqual(results[1][1],(48.85,2.35))
            self.assertEqual(places.results('paris',{},self.root,False),results[1:])
            request.assert_not_called()

    def test_extent_changes_identity_and_extra_does_not_edit_lock(self):
        exe = self.root/'game.exe'
        exe.touch()
        full = workflow.Project(self.root,exe,exe,'',False,self.view.center,'街区')
        args = full.options()
        with patch.object(workflow,'tiles',return_value=[]), patch.object(
                workflow,'fetch',side_effect=lambda _,p:dict(center=p,files=[])):
            old = workflow.select_area(args,full)
            self.assertNotIn('extent_m',storage.read(args.selection))
            small = replace(full,extent=(242,186))
            slug = workflow.select_area(args,small)
            self.assertNotEqual(slug,old)
            self.assertEqual(slug,workflow.select_area(args,small))
            for dimensions in [(501,200),(0,100),(100,101)]:
                with self.assertRaises(ValueError):
                    workflow.select_area(args,replace(full,extent=dimensions))
        evidence = self.root/'evidence'/(slug+'.json')
        evidence.parent.mkdir()
        storage.write(evidence,{'plot':{'height_m':20}})
        spec = jobs.current(args,slug)
        self.assertEqual(spec['extent_m'],[242,186])
        self.assertIn('supplemental_heights',spec)
        self.assertNotIn('supplemental_heights',storage.read(args.selection))
        evidence.write_text('[]',encoding='utf-8')
        with self.assertRaises(ValueError):
            jobs.current(args,slug)
