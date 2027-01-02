"""桌面生成器的后台任务。制作和复核都不需要启动交互式客户端。"""
from dataclasses import dataclass
from pathlib import Path
from types import SimpleNamespace

from ..build.progress import tracking
from ..production import catalog, delivery, jobs
from ..production.budget import check_resources, workers
from ..production.storage import batch, code, digest, read, verified, write
from ..regions.acquire import coverage, fetch, filename, tiles
from ..regions.extent import city_scale, validate


@dataclass(frozen=True)
class Project:
    root: Path
    game: Path
    bridge: Path
    slug: str
    online: bool = False
    center: tuple | None = None
    name: str = ''
    gain: float = .5
    extent: tuple = (500,500)

    def options(self):
        for path in (self.game, self.bridge):
            if not path.is_file():
                raise ValueError(f'找不到程序 {path}')
        return SimpleNamespace(game=self.game, bridge=self.bridge, work=self.root/'work',
                               cache=self.root/'tiles', patches=None, tier='high',
                               timeout=900 if max(self.extent)>2048 else 360,
                               selection=None)


def choices():
    options = {}
    for label in ('second','first'):
        for slug in batch(catalog.ROOT / 'production' / (label+'.json')):
            spec = catalog.load(slug)
            scene = catalog.scene_for(slug, spec)
            options[slug] = scene.NAME, tuple(scene.CENTER)
    return options


def selection_id(name, center, gain, extent):
    identity = [name, list(center), gain]
    if tuple(extent) != (500,500):
        identity.append(list(extent))
    return 'zz_local' + digest(identity)[:18]


def saved_area(root, slug):
    if not code(slug).startswith('zz_local'):
        raise ValueError('需要本地选区标识')
    spec = catalog.load(slug, root/'selections'/(slug+'.json'))
    center = tuple(spec['center'])
    extent = validate(spec.get('extent_m', (500,500)))
    coverage(center, extent)
    if spec['gain'] != .5 or selection_id(spec['name'],center,spec['gain'],extent) != slug:
        raise ValueError('选区名称、坐标或高差与记录不符')
    return spec['name'],center,extent


def history(root):
    paths = (root/'selections').glob('zz_local*.json')
    for path in sorted(paths,key=lambda p:p.stat().st_mtime_ns,reverse=True):
        try:
            yield saved_area(root, path.stem)
        except (KeyError, ValueError, TypeError, OSError):
            continue


def select_area(args, project):
    name = project.name.strip()
    lat, lon = project.center
    if (not name or len(name.encode()) > 90 or not name.isprintable()
            or any(c in name for c in '/\\:*?"<>|') or not -80 <= lat <= 80 or not -179 <= lon <= 179
            or not 0 < project.gain <= 1):
        raise ValueError('请检查地名、纬度（±80°）、经度（±179°）和高差比例（0 到 1）')
    center = [lat,lon]
    extent = list(validate(project.extent))
    coverage(center, extent)
    slug = selection_id(name,center,project.gain,extent)
    path = args.work.parent/'selections'/(slug+'.json')
    args.selection = path
    if path.exists():
        spec = catalog.load(slug, path)
        if ((name,center,project.gain) != (spec['name'],spec['center'],spec['gain'])
                or spec.get('extent_m',[500,500]) != extent):
            raise ValueError('本地选区与历史坐标不符')
    else:
        if city_scale(extent):
            args.work.parent.mkdir(parents=True, exist_ok=True)
            check_resources(args.work.parent, extent)
        request = (center,extent) if max(extent)>500 else (center,)
        if not project.online:
            missing = sum(not (args.cache/filename(t,u)).is_file() for t,u in tiles(*request))
            if missing:
                raise ValueError(f'本机缺少选区所需的 {missing} 个图块，请允许下载后重试')
        spec = fetch(args.cache,*request)
        spec.update(schema=1, automatic=True, slug=slug, name=name, gain=project.gain,
                    elevated=False, reserve={})
        if extent != [500,500]:
            spec['extent_m'] = extent
        path.parent.mkdir(parents=True, exist_ok=True)
        write(path,spec)
        args.fetched = True
    return slug


def gate(data):
    audit = read(data/'audit.json')
    walk = audit.get('walk', {})
    if walk.get('ok') is not True or not walk.get('ticks', 0) > 0:
        raise ValueError('没有通过原生移动实走，请检查存档工具版本以及路线记录')
    heights = read(data/'height-report.json')
    if not heights.get('summary') or not heights.get('buildings'):
        raise ValueError('缺少建筑高度来源记录')
    return audit, heights['summary']


@dataclass(frozen=True)
class Review:
    slug: str
    args: SimpleNamespace
    data: Path
    evidence: Path
    token: str

    def images(self):
        if verified(self.evidence,self.evidence.parent.name) != self.token:
            raise ValueError('画面已变化，请重新生成')
        images = read(self.evidence/'capture.json')['images']
        if len(images) != 3:
            raise ValueError('离屏验收缺图')
        return [self.evidence/img['file'] for img in images]


def generate(project, update):
    with tracking(update):
        return _generate(project, update)


def _generate(project, update):
    args = project.options()
    args.progress = update
    update('准备选区并获取缺失图块' if project.online else '准备本地选区', 5)
    slug = select_area(args, project) if project.center is not None else code(project.slug)
    args.heights = project.root/'heights'/(slug+'.json')
    spec = jobs.current(args, slug)
    extent = spec.get('extent_m', (500,500))
    if city_scale(extent):
        args.timeout = max(900, 300 + extent[0]*extent[1]//50_000)
    if project.online and not getattr(args, 'fetched', False):
        update('补齐缺少的图块', 10)
        catalog.sync(args.cache,spec)
    update('核对图块和来源', 15)
    try:
        catalog.check_inputs(args.cache, spec)
    except FileNotFoundError as error:
        raise ValueError('本机缺少图块，请允许下载后重试') from error
    update(f'准备 {workers(extent)} 个分块进程，提取地图与高程' if city_scale(extent)
           else '按实际范围提取道路、建筑与高程', 25)
    data = Path(jobs.build(args, slug, spec)['data'])
    gate(data)
    update('离屏拍摄街景、俯视和夜景', 68)
    shots = jobs.shots(args, slug, spec)
    update('核对画面尺寸、内容和制作凭据', 88)
    result = Review(slug,args,data,Path(shots['evidence']),shots['review_token'])
    result.images()
    update('等待逐图复核', 90)
    return result


def approve_review(review, checks):
    if tuple(checks) != (True,True,True):
        raise ValueError('请逐一核对街景、俯视和夜景')
    slug, args = review.slug, review.args
    gate(review.data)
    review.images()
    args.decisions = {slug:review.token}
    args.note = '制作端逐图确认街景、俯视和夜景'
    jobs.approve(args, slug, jobs.current(args,slug))


def export_map(review, checks, update):
    from ..publication.archive import export
    update('验证实走和复核记录', 2)
    approve_review(review, checks)
    args = review.args
    dest = args.work.parent/'public'/review.slug/review.token
    return export(review.data, review.evidence, args.cache, dest, update)


def finish(review, checks, save_root, update):
    update('验证实走和复核记录', 92)
    approve_review(review, checks)
    slug, args = review.slug, review.args
    args.output = args.work.parent/'releases'/slug/review.token
    if args.output.exists():
        jobs.accepted(args, slug)
        rows = read(args.output/'release.json')
        verified(args.output, digest(rows))
        if rows[slug]['review'] != review.token:
            raise ValueError('交付记录与当前复核不符')
    else:
        try:
            delivery.deliver(args,[slug])
        except SystemExit as exc:
            raise ValueError(str(exc)) from exc
    path = args.output
    if save_root is not None:
        from ..importer import install
        update('写入单人世界列表', 98)
        path = install(args.output,save_root,slug)
    update('已导入' if save_root is not None else '已生成独立包',100)
    return path
