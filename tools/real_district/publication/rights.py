"""署名和许可登记。只有已识别且与制作输入逐字节相同的图层可以导出。"""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import re
from urllib.request import urlopen

from ..production.storage import write
from ..regions.acquire import filename, tiles


def layer(notice, license, url):
    return dict(notice=notice, license=license, url=url)


VECTOR = {
    'features': layer('© OpenStreetMap contributors · https://www.openstreetmap.org/copyright',
                      'ODbL 1.0', 'https://opendatacommons.org/licenses/odbl/1-0/'),
    'schema': layer('© OpenMapTiles · https://openmaptiles.org/ · 矢量图块来自 https://openfreemap.org/',
                    'CC BY 4.0', 'https://creativecommons.org/licenses/by/4.0/'),
}

RELIEF = {
    'uk_lidar': layer('© Environment Agency copyright and/or database right 2015. All rights reserved.',
                      'Open Government Licence v3.0', 'https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/'),
    'eudem': layer('Europe terrain data produced using Copernicus data and information funded by the European Union - EU-DEM layers.',
                   'Copernicus · modified EU-DEM', 'https://land.copernicus.eu/en/data-policy'),
    'ned13': layer('U.S. National Elevation Dataset (1/3 arc-second) courtesy of the U.S. Geological Survey.',
                   'USGS public domain', 'https://www.usgs.gov/3d-elevation-program/about-3dep-products-services'),
    'srtm': layer('SRTM terrain data courtesy of the U.S. Geological Survey.',
                  'USGS public domain', 'https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits'),
    'gmted': layer('GMTED2010 terrain data courtesy of the U.S. Geological Survey.',
                   'USGS public domain', 'https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits'),
}


def identify(row):
    # URL 已由 audit 根据选区重新生成并核对。摘要与来源必须来自同一次请求。
    with urlopen(row['url'], timeout=40) as response:
        raw = response.read(16_000_001)
        header = (response.headers.get('X-Amz-Meta-X-Imagery-Sources')
                  or response.headers.get('X-Imagery-Sources') or '')
        if (response.geturl() != row['url'] or len(raw) != row['size']
                or sha256(raw).hexdigest() != row['sha256']):
            raise ValueError(f"高程来源版本变化 {row['file']}")
    sources = sorted({item.strip() for item in header.split(',')})
    for item in sources:
        if not re.fullmatch(r'[a-z0-9_]+/[\w.+/-]+', item) or item.split('/')[0] not in RELIEF:
            raise ValueError(f"高程来源未登记 {row['file']} · {item or '缺少来源'}")
    return row['file'], sources


def audit(spec, update):
    allowed = {'automatic', 'center', 'elevated', 'extent_m', 'files', 'gain', 'name', 'reserve', 'schema', 'slug'}
    if set(spec) - allowed:
        raise ValueError('含补充楼高、人工记录或未登记字段，需单独复核许可')
    terrain = []
    for (tile, url), row in zip(tiles(spec['center'], spec.get('extent_m')), spec['files'], strict=True):
        if (row.get('file') != filename(tile, url) or row.get('url') != url
                or set(row) != {'file', 'url', 'size', 'sha256'}):
            raise ValueError('上游图块地址或字段与选区不一致')
        if url.endswith('.png'):
            terrain.append(row)
    if not terrain or len(terrain) == len(spec['files']):
        raise ValueError('无法确定地图和地形来源')
    sources = {}
    with ThreadPoolExecutor(max_workers=3) as pool:
        for i, (name, items) in enumerate(pool.map(identify, terrain), 1):
            sources[name] = items
            update(f'已确认高程图块来源 {i} / {len(terrain)}', 15 + 20*i//len(terrain))
    keys = {item.split('/')[0] for items in sources.values() for item in items}
    return dict(schema=1, layers={**VECTOR, **{k: RELIEF[k] for k in sorted(keys)}},
                terrain_sources=sources, terrain_catalog='https://registry.opendata.aws/terrain-tiles/',
                database=['rebuild/features.json', 'rebuild/patch.json'], database_license='ODbL 1.0',
                terrain='rebuild/terrain.npy', inputs='rebuild/inputs.json')


def notices(folder, manifest):
    write(folder/'LICENSES.json', manifest)
    lines = ['街区地图数据来源与许可', '', '街道、水系、绿地与楼宇轮廓已裁切、投影、合并及估高。']
    for i, row in enumerate(manifest['layers'].values()):
        if i == len(VECTOR):
            lines += ['', '地形来自 Mapzen Terrain Tiles · https://registry.opendata.aws/terrain-tiles/',
                      '高程数据已裁切、重采样、平滑并调整了高差。Modified terrain data.']
        lines += [row['notice'], row['license'] + ' · ' + row['url']]
    lines += ['', '地物衍生数据库及地图精修差异随本包按 ODbL 1.0 提供，见 rebuild/features.json 和 patch.json。',
              '地形网格单独按上述高程来源条款提供。图层结构、游戏代码和独立美术各自保留适用许可。',
              '仅供游戏体验，不用于导航或测量。建筑外观、室内与高度包含程序生成内容。']
    return ('\n'.join(lines)+'\n').encode('utf-8')
