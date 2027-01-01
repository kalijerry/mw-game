"""地图视口与米制选框。选定范围保留在地理坐标中，与画布缩放和平移分开。"""
from dataclasses import dataclass, replace
from math import log2

from ..atlas.projection import meters_per_pixel, project, unproject
from ..production.budget import budget, workers
from ..regions.acquire import coverage
from ..regions.extent import city_scale

FULL = (500,500)


@dataclass(frozen=True)
class Area:
    center: tuple
    extent: tuple = FULL

    @property
    def label(self):
        w,h = self.extent
        return f'{w} × {h} 米'

    @property
    def error(self):
        lat,lon = self.center
        if not (-80 <= lat <= 80 and -179 <= lon <= 179):
            return '中心超出支持范围，请移回纬度 ±80°、经度 ±179° 内。'
        try:
            coverage(self.center, self.extent)
        except ValueError as exc:
            return str(exc)
        return ''

    @property
    def valid(self):
        return not self.error

    @property
    def cost(self):
        width,depth = self.extent
        plan = budget(self.extent)
        mode = f'{workers(self.extent)} 进程' if city_scale(self.extent) else '预计'
        return (f'{width*depth/1e6:.3f} km²  ·  {plan.columns:,} 个区块柱\n'
                f'{mode} · 内存 {plan.memory/2**30:.1f} GiB · 磁盘 {plan.disk/2**30:.1f} GiB')

    def fit(self, size):
        mpp = max(n/max(1,d-106) for n,d in zip(self.extent,size))
        return max(2,min(19,int(log2(meters_per_pixel(self.center[0],0)/mpp))))


@dataclass(frozen=True)
class View:
    center: tuple
    zoom: int
    size: tuple

    def geo(self, point):
        x,y = project(*self.center,self.zoom)
        return unproject(x+point[0]-self.size[0]/2,y+point[1]-self.size[1]/2,self.zoom)

    def pixel(self, coords):
        x,y = project(*self.center,self.zoom)
        px,py = project(*coords,self.zoom)
        span = 256*2**self.zoom
        return ((px-x+span/2)%span-span/2+self.size[0]/2,py-y+self.size[1]/2)

    def pan(self, dx,dy):
        return replace(self,center=self.geo((self.size[0]/2-dx,self.size[1]/2-dy)))

    def scale(self, delta, pivot):
        view = replace(self,zoom=max(2,min(19,self.zoom+delta)))
        x,y = view.pixel(self.geo(pivot))
        return view.pan(pivot[0]-x,pivot[1]-y)

    def bounds(self, area):
        x,y = self.pixel(area.center)
        unit = meters_per_pixel(area.center[0],self.zoom)
        w,h = (n/unit/2 for n in area.extent)
        return (x-w,y-h,x+w,y+h)

    def drag(self, start, end, previous):
        dx,dy = (abs(a-b) for a,b in zip(start,end))
        if max(dx,dy) < 5:
            return Area(self.geo(end),previous.extent)
        center = self.geo(tuple((a+b)/2 for a,b in zip(start,end)))
        unit = meters_per_pixel(center[0],self.zoom)
        widths = tuple(2*round(d*unit/2) for d in (dx,dy))
        return Area(center,widths)
