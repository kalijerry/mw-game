"""读取 TW 公开套绘图的地上楼层字段，保留可追溯的许可证索引。"""
from datetime import datetime, timezone
from io import BytesIO
import re
from urllib.request import Request, urlopen
from zipfile import ZipFile

from rasterio.crs import CRS
from rasterio.warp import transform_bounds, transform_geom
import shapefile
from shapely.geometry import shape

from ..production.storage import file_hash, read, write
from .geometry import WINDOW, bounds, local
from .providers import Feature


URL = ('https://data.taipei/api/dataset/af067fb6-9e47-4f4c-a484-e72eba161319/'
       'resource/ccdfe8df-ef54-4c13-a93d-ba42968ced3b/download')
LIMIT = 12_000_000


def archive(cache):
    return cache / 'tw-footprints.zip'


def read_lock(cache):
    info = read(cache / 'tw-permits.json')
    if info.get('url') != URL or info.get('sha256') != file_hash(archive(cache)):
        raise ValueError('开放许可图快照不符')
    return info


def fetch(cache):
    if (cache / 'tw-permits.json').exists():
        read_lock(cache)
        return
    request = Request(URL, headers={'User-Agent': 'mw-game-district-elevation/1.0'})
    with urlopen(request, timeout=40) as response:
        raw = response.read(LIMIT + 1)
    if not 0 < len(raw) <= LIMIT:
        raise ValueError('许可图响应大小超出范围')
    with archive(cache).open('xb') as stream:
        stream.write(raw)
    write(cache / 'tw-permits.json', dict(url=URL, sha256=file_hash(archive(cache)),
                                         retrieved_utc=datetime.now(timezone.utc).isoformat()))


def recorded_floors(key, count):
    label = re.fullmatch(r'\d{2,3}\.\d{4}\s*\.(\d{1,2})F', key)
    if label and type(count) is int and 1 <= count <= 79 and int(label[1]) == count:
        return count
    return None


def features(cache, center):
    with ZipFile(archive(cache)) as zipped:
        extensions = {item.filename.rsplit('.', 1)[-1]: item for item in zipped.infolist()}
        if any(i.file_size > LIMIT * 4 for i in extensions.values()):
            raise ValueError('许可图数据解包大小超出范围')
        epsg = CRS.from_wkt(zipped.read(extensions['prj']).decode('ascii')).to_epsg()
        if epsg != 3826 or zipped.read(extensions['cpg']).strip() != b'UTF-8':
            raise ValueError('许可图投影或编码有变化')
        slots = {ext: BytesIO(zipped.read(extensions[ext])) for ext in ('shp', 'shx', 'dbf')}
        with shapefile.Reader(**slots, encoding='utf-8') as source:
            query = transform_bounds('EPSG:4326', 'EPSG:3826', *bounds(center))
            for row in source.iterShapeRecords(bbox=query):
                if row.shape.shapeType == shapefile.NULL:
                    continue
                props = row.record.as_dict()
                key = props['budatt_no'].strip()
                polygon = shape(transform_geom('EPSG:3826', 'EPSG:4326', row.shape.__geo_interface__))
                if not polygon.is_valid or polygon.geom_type not in {'Polygon', 'MultiPolygon'}:
                    continue
                plot = local(polygon, center).intersection(WINDOW)
                if plot.area >= 8:
                    floors = recorded_floors(key, props['bud_floor'])
                    yield Feature(f'{key}:{row.record.oid}', plot, floors=floors)
