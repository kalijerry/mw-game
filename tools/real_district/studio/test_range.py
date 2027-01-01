"""验证大范围选区、按边界取样与俯视图坐标。"""
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch

from ..build.world import World
from ..production import catalog, checks, storage
from ..regions.extent import bounds, field
from ..regions.pipeline import check_views
from . import workflow
from .plot_map import location
from .viewport import Area, View


class RangeTest(TestCase):
    def test_rectangular_and_area_budget(self):
        center = (25.0561,121.51)
        for side in [(1000,1000),(2048,2048),(4096,1024),(4096,4096),(5120,1280),(16384,16384),(32768,26000),(4096,16386),(540,42)]:
            area = Area(center,side)
            self.assertTrue(area.valid)
            self.assertIn('GiB',area.cost)
            canvas = (850,580)
            view = View(area.center,area.fit(canvas),canvas)
            x,y,a,b = view.bounds(area)
            self.assertTrue(0<x<a<850 and 0<y<b<580)
            self.assertEqual(view.drag((x,y),(a,b),area).extent,side)
        self.assertIn('16,384 个区块柱',Area(center,(2048,2048)).cost)
        for size in [(0,600),(True,2),(900,101),(100_000_000,4),(500,100_000_000)]:
            self.assertFalse(Area(center,size).valid)

    def test_expanded_lock_and_online_sync(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            exe = root/'test.exe'
            exe.touch()
            center = (25.0561,121.51)
            project = workflow.Project(root,exe,exe,'',True,center,'街区',extent=(1280,720))
            args = project.options()
            with patch.object(workflow,'fetch',return_value=dict(center=list(center),files=[])) as fetch:
                slug = workflow.select_area(args,project)
                self.assertEqual(workflow.select_area(args,project),slug)
                fetch.assert_called_once_with(args.cache,list(center),[1280,720])
            spec = storage.read(args.selection)
            with patch.object(catalog,'fetch',return_value=spec) as fetch:
                catalog.sync(args.cache,spec)
                fetch.assert_called_once_with(args.cache,list(center),[1280,720],stage=(10,14))

    def test_edges_and_camera_use_both_axes(self):
        self.assertEqual(checks.border_probes(World()),[])
        field_size = field([1280,720])
        world = World(bounds=bounds(field_size))
        probes = checks.border_probes(world)
        self.assertEqual(len(probes),8)
        self.assertIn((639,-360),probes)
        self.assertIn((-251,0),probes)
        views = dict.fromkeys(('street','above'),(502,91,218,0,0))
        check_views(world,views)
        views['above'] = 0,72,360,0,0
        with self.assertRaisesRegex(ValueError,'越界'):
            check_views(world,views)
        self.assertEqual(location(dict(center=(320,-180)),(320,180),field_size),(240,45))

    def test_wrong_native_edge_fails(self):
        w = World(bounds=bounds([1024,320]))
        for x,z in checks.border_probes(w):
            w.surface[x,z] = 64
            w.paint(x,z,63,64,'grass')
        with patch.object(checks.native,'snapshots',return_value=[{'version':w.version,'blocks':[]}]*8):
            with self.assertRaisesRegex(ValueError,'边缘'):
                checks.check_borders(w,'bridge','path')
