"""按已公布的投影和逐栋记录读取珠三角估高切片。"""

import shapefile
from rasterio.crs import CRS
from rasterio.warp import transform_bounds, transform_geom
from shapely.geometry import shape

from ..production.storage import file_hash, read
from ..regions.height_evidence import metres
from .geometry import WINDOW, bounds, local
from .providers import Feature
from .review import compare


NAME = 'processed_zhusanjiaoyi20220302_all'
EXTENSIONS = ('shp', 'shx', 'dbf', 'prj', 'cpg')


def source(cache):
    lock = cache / 'cn-snapshot.json'
    if read(lock) != {ext: file_hash(cache / f'{NAME}.{ext}') for ext in EXTENSIONS}:
        raise ValueError('珠三角逐栋模型切片摘要不符')
    return f'cn_building_model@{file_hash(lock)}'


def features(cache, center):
    crs = CRS.from_wkt((cache / f'{NAME}.prj').read_text('ascii'))
    if crs.to_epsg() != 3857 or (cache / f'{NAME}.cpg').read_bytes().strip() != b'UTF-8':
        raise ValueError('珠三角模型切片投影或编码不符')
    query = transform_bounds('EPSG:4326', crs, *bounds(center))
    with shapefile.Reader(str(cache / f'{NAME}.shp'), encoding='utf-8') as records:
        for row in records.iterShapeRecords(bbox=query, fields=['merged_id', 'Height']):
            if row.shape.shapeType == shapefile.NULL:
                continue
            values = row.record.as_dict()
            height = values['Height']
            if not metres(height):
                continue
            polygon = shape(transform_geom(crs, 'EPSG:4326', row.shape.__geo_interface__))
            if polygon.geom_type not in {'Polygon', 'MultiPolygon'} or not polygon.is_valid:
                continue
            plot = local(polygon, center).intersection(WINDOW)
            if plot.area >= 8:
                yield Feature(str(values['merged_id']), plot, round(height, 1))


def validate(buildings, prior, source_features):
    from ..regions.height_evidence import footprint
    from .geometry import FootprintIndex
    from .review import checked_plots

    index = FootprintIndex(source_features)
    comparisons = []
    for plot, row in checked_plots(buildings, prior):
        # 栅格独立于该逐栋模型。使用所有匹配的上一批栅格记录和直接底图高度。
        if (row.get('supplemental_method') != 'manual_estimate'
                and row['method'] != 'render_height'):
            continue
        candidate, details = index.match(footprint(plot)[0])
        if candidate is None or details['iou'] < .80:
            continue
        reference = (row.get('evidence') or {}).get('height_m') or row['height_m']
        comparisons.append((candidate.height_m - reference, row['baseline_m'] - reference))
    return compare(comparisons)
