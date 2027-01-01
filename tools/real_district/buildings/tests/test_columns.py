"""同款竖列可共享写入段，屋内空隙和未涉及的地面保持原样。"""
from unittest import TestCase

from tools.real_district.build.world import CODES
from tools.real_district.buildings.columns import _profile, _pattern


class ColumnsTest(TestCase):
    def test_opening_stairs_and_setback(self):
        style = ('brick','metal','white','slab',4,1)

        def column(face,top,door,stair):
            base,runs = _profile([64,68,72],76,style,64,face,top,door,stair)
            cells = {}
            for offset,values in runs:
                for i,code in enumerate(values):
                    pos = base+offset+i
                    self.assertNotIn(pos,cells)
                    cells[pos] = bytes([code])
            return cells

        self.assertNotIn(68,column(0,0,False,True))
        self.assertNotIn(66,column(1,1,True,False))
        self.assertEqual(column(0,None,False,False)[72],CODES['metal'])
        self.assertNotIn(76,column(0,None,False,False))
        self.assertEqual(column(1,1,False,False)[77],CODES['metal'])
        self.assertNotIn(77,column(0,0,False,False))
        self.assertEqual(column(0,0,False,False)[76],CODES['slab'])

    def test_orientation_and_period(self):
        for z in range(-9,10):
            face = _pattern([(1,0)],0,z,4,1)
            self.assertEqual(face,_pattern([(0,1)],z,0,4,1))
            self.assertEqual(bool(face & 2),z%6 >= 1)
            self.assertEqual(bool(face & 4),z%4 >= 1)
            self.assertEqual(bool(face & 8),z%6 in (2,3))
