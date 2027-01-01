"""由本次导出的实柱提取 4 米远景。每页与原生 8×8 柱区域对齐。"""
from pathlib import Path
import struct
import subprocess

from .progress import status
from .world import HEIGHT, PALETTE
from ..regions.extent import city_scale

HEADER = struct.Struct('<8sqqIIH')
PAGE = 2048
CELL = struct.Struct('<16H')


def enabled(bounds):
    x0, z0, x1, z1 = bounds
    return city_scale((x1-x0, z1-z0))


def require_bridge(exe):
    result = subprocess.run([exe, 'capabilities'], capture_output=True, timeout=20,
                            creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
    if result.returncode or b'city-v1' not in result.stdout.split():
        raise ValueError('城市分层生成需要新版原生建档工具，请同时更新工坊与游戏')


def sample(tile):
    # 在格心附近取第二高点，滤掉单柱路灯。最低九位是顶面高度，其余是材质编号。
    values = []
    for z in range(1, 16, 4):
        for x in range(1, 16, 4):
            start = (z*16+x)*HEIGHT
            group = []
            for offset in (0, HEIGHT, 16*HEIGHT, 17*HEIGHT):
                pos = start+offset
                stack = tile[pos:pos+HEIGHT].rstrip(b'\0')
                group.append((len(stack), stack[-1] if stack else 0))
            top, material = sorted(group)[-2]
            values.append(top | material << 9)
    return CELL.pack(*values)


class Horizon:
    """边传输边写盘，只驻留当前页。精修时仅替换改动柱的样本。"""
    def __init__(self, directory, bounds, base):
        self.file = Path(directory).parent / 'city.horizon'
        self.base = base
        x0, z0, x1, z1 = bounds
        self.x, self.z = x0//128, z0//128
        self.width = (x1-1)//128+1-self.x
        self.height = (z1-1)//128+1-self.z
        self.index = None
        self.page = bytearray(PAGE)
        names = ' '.join('base:'+name for name in PALETTE.values()).encode()
        if HEIGHT > 511 or len(PALETTE) > 128 or HEADER.size+len(names) > PAGE:
            raise ValueError('远景材质表或世界高度超限')
        self.header = HEADER.pack(b'MWCITY01', self.x, self.z, self.width, self.height, len(names)) + names

    def __enter__(self):
        self.out = self.file.open('w+b' if self.base else 'r+b')
        try:
            if self.base:
                self.out.write(self.header.ljust(PAGE, b'\0'))
                self.out.truncate(PAGE*(1+self.width*self.height))
            elif self.out.read(len(self.header)) != self.header:
                raise ValueError('远景底图与精修范围不符')
        except BaseException:
            self.out.close()
            raise
        return self

    def _flush(self):
        if self.index is not None:
            self.out.seek(self.index*PAGE)
            self.out.write(self.page)

    def put(self, x, z, data):
        rx, rz = x//8-self.x, z//8-self.z
        if not (0 <= rx < self.width and 0 <= rz < self.height):
            raise ValueError('远景柱越界')
        index = 1+rx+rz*self.width
        if index != self.index:
            self._flush()
            self.index = index
            self.out.seek(index*PAGE)
            if self.out.readinto(self.page) != PAGE:
                raise ValueError('远景页缺失')
        offset = (x%8+z%8*8)*CELL.size
        self.page[offset:offset+CELL.size] = data

    def __exit__(self, kind, exc, tb):
        with self.out:
            if kind is None:
                self._flush()

    def finish(self, directory):
        if not self.base:
            status('已按精修结果更新城市远景轮廓', 57)
            self.file.replace(Path(directory) / self.file.name)
