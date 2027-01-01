"""把经过核对的公共建筑数据统一为米制候选，原始快照保存在仓库外。"""
from dataclasses import dataclass
from urllib.parse import urlencode

from shapely.geometry import box, shape

from ..regions.height_evidence import metres
from .geometry import WINDOW, bounds, local


PAGE = 1000
HK = ('https://portal.csdi.gov.hk/server/rest/services/common/'
      'landsd_rcd_1637211194312_35158/FeatureServer/0/query')
NY = ('https://services6.arcgis.com/yG5s3afENB5iO9fj/arcgis/rest/services/'
      'BUILDING_view/FeatureServer/0/query')
FR = 'https://data.geopf.fr/wfs'
PARIS = ('https://carto2.apur.org/apur/rest/services/OPENDATA/'
         'EMPRISE_BATIE_PARIS/MapServer/0/query')
DE = 'https://gdi.berlin.de/services/wfs/ua_gebaeudehoehen'
SOURCES = {'hk': 'hk_cadastre', 'us': 'us_city_footprints',
           'fr': 'fr_topography', 'de': 'de_city_roof_heights'}
CRS84 = 'urn:ogc:def:crs:OGC::CRS84'


@dataclass(frozen=True)
class Feature:
    feature_id: str
    geometry: object
    height_m: float | None = None
    floors: int | None = None


def query(region, center, offset=0):
    west, south, east, north = bounds(center)
    bbox = ','.join(f'{coordinate:.8f}' for coordinate in (west, south, east, north))
    if region in {'hk', 'us', 'fr_apur'}:
        endpoint, fields, order = {
            'hk': (HK, 'BuildingCSUID,BaseHeight,TopHeight,Storeys,Status', 'OBJECTID'),
            'us': (NY, 'DOITT_ID,HEIGHT_ROOF,LAST_STATUS_TYPE,FEATURE_CODE', 'OBJECTID'),
            'fr_apur': (PARIS, 'objectid,n_sq_eb,h_med,h_min,h_max,b_dalle', 'objectid'),
        }[region]
        params = dict(f='geojson', where='1=1', geometry=bbox, geometryType='esriGeometryEnvelope',
                      spatialRel='esriSpatialRelIntersects', inSR=4326, outSR=4326,
                      orderByFields=order, outFields=fields, resultOffset=offset,
                      resultRecordCount=PAGE)
    else:
        endpoint, layer, order = {
            'fr': (FR, 'BDTOPO_V3:batiment', 'cleabs'),
            'de': (DE, 'ua_gebaeudehoehen:gebaeudehoehen', 'gisid'),
        }[region]
        params = dict(service='WFS', version='2.0.0', request='GetFeature', typeNames=layer,
                      srsName=CRS84, bbox=f'{bbox},{CRS84}', sortBy=order,
                      outputFormat='application/json', count=PAGE, startIndex=offset)
    return endpoint + '?' + urlencode(params)


def numeric(value):
    if type(value) in (float, int):
        return value
    return None


def attributes(region, props):
    if region == 'hk':
        base, top = numeric(props['BaseHeight']), numeric(props['TopHeight'])
        active = props['Status'] == 'Active'
        height = top - base if base is not None and top is not None else None
        return props['BuildingCSUID'], active, height, props['Storeys']
    if region == 'fr':
        accuracy = numeric(props['precision_altimetrique'])
        height = props['hauteur'] if accuracy is not None and 0 < accuracy <= 5 else None
        active = props['etat_de_l_objet'] == 'En service'
        return props['cleabs'], active, height, props['nombre_d_etages']
    if region == 'fr_apur':
        lower, height, upper = (numeric(props[field]) for field in ('h_min', 'h_med', 'h_max'))
        ordered = all(value is not None for value in (lower, height, upper)) and lower <= height <= upper
        return props['n_sq_eb'], True, height if ordered else None, None
    if region == 'de':
        return f"{props['gml_id']}:{props['gisid']}", True, props['hoehe'], None
    roof = numeric(props['HEIGHT_ROOF'])
    active = (str(props['FEATURE_CODE']) in {'1006', '2100', '5110'}
              and props['LAST_STATUS_TYPE'] not in {'Demolition', 'Marked for Construction'})
    return props['DOITT_ID'], active, roof * .3048 if roof else None, None


def features(region, center, pages):
    """缺高度的完整轮廓也参与排歧。经纬度和响应 CRS 须与实际查询一致。"""
    envelope = box(*bounds(center, padding=1500))
    ids = set()
    for page in pages:
        crs = page.get('crs', {}).get('properties', {}).get('name')
        if (page.get('type') != 'FeatureCollection' or crs not in
                (None, 'EPSG:4326', 'urn:ogc:def:crs:CRS::84', 'urn:ogc:def:crs:EPSG::4326')):
            raise ValueError('独立来源的坐标系统或要素集合无效')
        for feature in page['features']:
            key, active, height, floors = attributes(region, feature['properties'])
            if not active or key is None or feature['geometry'] is None:
                continue
            key = str(key)
            geometry = shape(feature['geometry'])
            if geometry.geom_type not in {'Polygon', 'MultiPolygon'} or not geometry.is_valid:
                continue
            if not envelope.intersects(geometry):
                raise ValueError(f'独立来源轮廓超出查询附近 {key}')
            clipped = local(geometry, center).intersection(WINDOW)
            if clipped.area < 8:
                continue
            if key in ids:
                raise ValueError(f'独立来源编号重复 {key}')
            ids.add(key)
            yield Feature(key, clipped, round(height, 3) if metres(height) else None,
                          floors if type(floors) is int and 1 <= floors <= 79 else None)
