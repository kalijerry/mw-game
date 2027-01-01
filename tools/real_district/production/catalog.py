"""制作清单与场景注册。目录中每个新街区由一份来源锁和同名精修模块组成。"""
from importlib import import_module
from importlib.metadata import version
from pathlib import Path

from shapely.geometry import Polygon

from ..regions.acquire import fetch, verify
from ..regions.vectors import extract
from .storage import code, digest, file_hash, read, write

ROOT = Path(__file__).resolve().parents[1]
SCENES = ROOT / 'districts'


def load(slug, selection=None):
    code(slug)
    if selection is not None:
        spec = read(selection)
        if (not slug.startswith('zz_local') or spec.get('slug') != slug
                or spec.get('schema') != 1 or not spec.get('automatic')):
            raise ValueError('本地选区与制作清单不匹配')
        return spec
    if len(slug) == 2:
        return read(ROOT / 'regions' / (slug + '.json'))
    spec = read(SCENES / (slug + '.json'))
    if (spec.get('schema') != 1 or spec.get('slug') != slug or not spec['name'].strip()
            or not 0 < spec['gain'] <= 1 or not isinstance(spec['elevated'], bool)):
        raise ValueError('街区锁无效')
    return spec


def scene_for(slug, spec):
    if spec.get('automatic'):
        from .automatic import Neighborhood
        return Neighborhood(spec)
    scene = import_module(f'tools.real_district.districts.{code(slug)}')
    if list(scene.CENTER) != spec['center'] or scene.NAME != spec.get('name', scene.NAME):
        raise ValueError('快照中心或显示名与精修模块不一致')
    return scene


def freeze(args):
    slug = code(args.slug)
    lat, lon = args.center
    if (len(slug) == 2 or not -80 <= lat <= 80 or not -179 <= lon <= 179 or
            not 0 < args.gain <= 1 or not args.name.strip() or len(args.name.encode()) > 96):
        raise ValueError('请核对标识、中心、名称和高差比例')
    spec = fetch(args.cache, args.center)
    data, _ = extract(args.cache, args.center, spec)
    plots = {p['id']: p for p in data['buildings']}
    reserved = {}
    for key in args.reserve:
        p = plots[key]
        c = Polygon(p['ring'], p['holes']).centroid
        reserved[key] = [round(c.x, 3), round(c.y, 3)]
    spec.update(schema=1, slug=slug, name=args.name, gain=args.gain, elevated=args.elevated,
                reserve=reserved)
    if args.inspect:
        write(args.inspect, data)
    write(args.output, spec)


def sync(cache, spec):
    extent = spec.get('extent_m',[500,500])
    result = fetch(cache, spec['center'],extent) if max(extent)>500 else fetch(cache, spec['center'])
    if result['files'] != spec['files']:
        raise ValueError('上游文件与锁定版不符，使用已留存的输入或单独制作新版')
    return dict(tiles=len(result['files']))


def recipe(slug, spec):
    files = [ROOT / 'regions/SOURCES.md', ROOT / 'regions/requirements.txt']
    if spec.get('supplemental_heights'):
        files.append(ROOT / 'elevation/SOURCES.md')
    if not spec.get('automatic'):
        files.append(SCENES / (code(slug)+'.py'))
    for part in ('regions', 'production', 'build', 'edits', 'buildings', 'furniture'):
        files.extend(p for p in (ROOT / part).glob('*.py') if not p.name.startswith('test_') and p.name != 'delivery.py')
    deps = {k: version(k) for k in ('shapely', 'pillow', 'mapbox-vector-tile', 'mercantile', 'numpy')}
    return digest([spec, deps, {p.relative_to(ROOT).as_posix(): file_hash(p) for p in files}])


def check_inputs(cache, spec):
    for _ in verify(cache, spec['center'], spec):
        pass
