"""大地图从范围选择到高程、缩略图和恢复的关键契约。"""
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch

import numpy as np
from PIL import Image

from ..build.preview import draw
from ..build.world import World
from ..production import block_lock, budget, checks, storage
from ..regions.acquire import coverage
from ..regions.relief_grid import sample
from . import workflow


class CityFlowTest(TestCase):
    def test_large_selection_and_guard(self):
        coverage((51.49,-.15),(53248,20560))
        with self.assertRaisesRegex(ValueError,'投影'):
            coverage((80,0),(3_000_000,3_000_000))
        self.assertEqual(budget.workers((500,500)),1)
        with patch.object(budget.os,'cpu_count',return_value=17):
            self.assertEqual(budget.workers((20000,20000)),4)
        self.assertLess(budget.budget((20000,20000)).memory,20*2**30)
        probes = checks.border_probes(World(bounds=(-10000,-9000,10000,9000)))
        for x in (-8193,-8192,8191,8192):
            self.assertIn((x,0),probes)
            self.assertIn((0,x),probes)

    def test_resource_preflight_and_history(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            file = root/'bridge'
            file.touch()
            plan = workflow.Project(root,file,file,'',True,(51.5,-.1),'沿河街区',extent=(20000,3200))
            args = plan.options()
            with patch.object(budget,'available_memory',return_value=1), patch.object(workflow,'fetch') as get:
                with self.assertRaisesRegex(ValueError,'内存|制作盘'):
                    workflow.select_area(args,plan)
                get.assert_not_called()
            with patch.object(workflow,'check_resources'), patch.object(workflow,'fetch',return_value={
                    'center':list(plan.center),'extent_m':list(plan.extent),'files':[]}) as get:
                slug = workflow.select_area(args,plan)
                self.assertEqual(workflow.select_area(args,plan),slug)
                get.assert_called_once()
            (root/'selections'/'zz_localbroken.json').write_text('!',encoding='utf-8')
            self.assertEqual(list(workflow.history(root)),[(plan.name,plan.center,plan.extent)])
            spec = storage.read(args.selection)
            args.selection.unlink()
            storage.write(args.selection,dict(spec,name='另一街区'))
            self.assertEqual(list(workflow.history(root)),[])

    def test_per_version_lock(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            with block_lock.writer(root):
                with self.assertRaises(ValueError), block_lock.writer(root):
                    self.fail()
                with block_lock.writer(root/'other'):
                    pass
            with block_lock.writer(root):
                pass

    def test_terrain_filter_crosses_internal_edges(self):
        image = Image.fromarray(np.tile(np.arange(60,dtype='f'),(60,1)))
        with TemporaryDirectory() as directory:
            grids = []
            for width in (128,1024):
                grid = sample(image,(1,1,59,59),(320,256),96,Path(directory)/str(width),size=width)
                grids.append(grid.copy())
                self.assertFalse(grid.flags.writeable)
                grid._mmap.close()
            np.testing.assert_allclose(grids[0],grids[1],atol=.25)
            self.assertTrue(np.all(np.diff(grids[0],axis=1)>=0))

    def test_compact_preview_keeps_map_extent(self):
        with TemporaryDirectory() as directory:
            path = Path(directory)/'final.png'
            world = World(bounds=(-2500,-2,2500,2))
            for x in range(-2500,2500):
                for z in range(-2,2):
                    world.paint(x,z,10,10,'grass' if x<0 else 'water')
            draw(world,path)
            with Image.open(path) as large, Image.open(path.with_suffix('.small.png')) as thumb:
                self.assertEqual(large.size,(5000,4))
                self.assertEqual(thumb.size,(1024,1))
                self.assertNotEqual(thumb.getpixel((0,0)),thumb.getpixel((1023,0)))
                self.assertEqual(large.getpixel((20,2)),thumb.getpixel((0,0)))
