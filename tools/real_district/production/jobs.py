"""确定性批次阶段。已有目录只读校验，失败不覆盖旧版。"""
from contextlib import ExitStack

from PIL import Image, ImageStat

from ..build.progress import status
from ..build.offscreen import render
from ..build.stage_storage import deduplicate_worlds
from ..build.world import scratch_path
from .budget import check_resources, workers
from .block_lock import writer
from ..regions.extent import city_scale
from ..regions.pipeline import finish, prepare
from . import catalog, checks
from .profile import generate
from .storage import digest, file_hash, has_stage, publish, read, seal, verified, write


def current(args, slug):
    spec = catalog.load(slug, getattr(args, 'selection', None))
    if hasattr(args, 'work'):
        extra = args.work.parent/'evidence'/(slug+'.json')
        if extra.is_file():
            rows = read(extra)
            if not isinstance(rows, dict):
                raise ValueError('补充高度必须按轮廓编号记录')
            if rows:
                spec['supplemental_heights'] = rows
    overrides = getattr(args, 'heights', None)
    if overrides and overrides.exists():
        rows = read(overrides)
        if not isinstance(rows, dict):
            raise ValueError('本地建筑高度校正格式无效')
        if rows:
            spec.setdefault('building_heights', {}).update(rows)
    return spec


def build_id(args, slug, spec):
    patch = args.patches / f'{slug}.json' if args.patches else None
    key = digest([catalog.recipe(slug, spec), file_hash(args.bridge), file_hash(patch) if patch else None])
    return args.work / slug / key, key, patch


def build(args, slug, spec):
    folder, key, patch = build_id(args, slug, spec)
    catalog.check_inputs(args.cache, spec)
    dest = folder / 'data'
    cached = has_stage(dest, key)
    if not cached:
        scene = catalog.scene_for(slug, spec)
        with publish(dest) as tmp, ExitStack() as resources:
            extent = spec.get('extent_m', (500, 500))
            check_resources(tmp.parent, extent)
            blocks = folder / 'blocks' if city_scale(extent) else None
            if blocks is not None:
                resources.enter_context(writer(folder))
            token = scratch_path.set(tmp.parent)
            resources.callback(scratch_path.reset, token)

            def generate_world(data, heights, gain):
                generated = generate(data, heights, spec, blocks=blocks, workers=workers(extent))
                resources.callback(generated[0].close)
                return generated

            progress = getattr(args,'progress',None)
            world, doors, data, spawn = prepare(args.bridge, tmp, scene, spec, args.cache,
                                                generator=generate_world,progress=progress)
            original = checks.openings(world, doors)
            if not original:
                raise ValueError('没有可用的临街入口')
            if progress:
                progress(f'重放精修并核对 {len(original):,} 个入口', 52)
            info = finish(args.bridge, tmp, scene, world, doors, data, spawn, read(patch) if patch else None)
            checks.gate(scene, info, world, doors, original, len(slug) > 2)
            if progress:
                progress('读回场地边缘并用玩家控制器实走', 61)
            checks.audit(tmp, args.bridge, world, doors, info)
            if key != build_id(args, slug, current(args, slug))[1]:
                raise ValueError('制作过程中输入已变化')
            status('核对可复用的只读区域', 65)
            deduplicate_worlds(tmp, info['files'])
            status('校验文件并封存制作结果', 66)
            seal(tmp, key)
    info = read(dest / 'result.json')
    return dict(cached=cached, data=str(dest), edits=info['edits'], entries=info['entries'])


def shots_id(args, slug, spec):
    folder, key, _ = build_id(args, slug, spec)
    data = folder / 'data'
    tag = digest([verified(data, key), file_hash(args.game), args.tier, '1920x1080'])
    return data, folder / tag, tag


def inspect_images(images, schedule):
    rows = []
    for name, hour in schedule:
        path = images / f'district-{name}-{hour:02d}.png'
        with Image.open(path) as img:
            if img.size != (1920, 1080) or img.format != 'PNG':
                raise ValueError(f'尺寸或格式异常 {path}')
            img.load()
            stats = ImageStat.Stat(img.convert('L'))
        if stats.stddev[0] < 1:
            raise ValueError(f'疑似空白帧 {path}')
        rows.append(dict(file=path.name, hour=hour, pose=name, sha256=file_hash(path),
                         mean=round(stats.mean[0], 2), deviation=round(stats.stddev[0], 2)))
    if len({r['sha256'] for r in rows}) != 3:
        raise ValueError('三个机位的截图重复或缺失')
    return rows


def shots(args, slug, spec):
    data, folder, tag = shots_id(args, slug, spec)
    dest = folder / 'evidence'
    cached = has_stage(dest, tag)
    if not cached:
        poses = read(data / 'result.json')['views']
        schedule = [('street', 12), ('above', 12), ('night' if 'night' in poses else 'street', 0)]
        with publish(dest) as tmp:
            render(args.game, data / 'world', tmp, [], [], args.tier, poses=poses,
                   schedule=schedule, timeout=args.timeout)
            status('检查三张离屏图是否清晰完整', 87)
            rows = inspect_images(tmp, schedule)
            write(tmp / 'capture.json', dict(views=poses, images=rows, game=file_hash(args.game), tier=args.tier))
            if tag != shots_id(args, slug, current(args, slug))[2]:
                raise ValueError('拍摄期间输入已变化')
            seal(tmp, tag)
    return dict(cached=cached, evidence=str(dest), review_token=verified(dest, tag))


def approve(args, slug, spec):
    _, folder, tag = shots_id(args, slug, spec)
    token = verified(folder / 'evidence', tag)
    if args.decisions.get(slug) != token or not args.note.strip():
        raise ValueError('缺少本版逐图复核记录或凭据已过期')
    record = folder / 'accepted.json'
    if record.exists():
        if read(record)['token'] != token:
            raise ValueError('旧复核凭据与当前画面不符')
    else:
        write(record, dict(token=token, note=args.note, slug=slug))
    return dict(accepted=token)


def accepted(args, slug):
    spec = current(args, slug)
    data, folder, tag = shots_id(args, slug, spec)
    evidence = folder / 'evidence'
    token = verified(evidence, tag)
    review = read(folder / 'accepted.json')
    if review['slug'] != slug or not review['note'].strip() or review['token'] != token:
        raise ValueError(f'{slug} 未完成本版复核')
    return data, evidence, review


def task(args, slug):
    try:
        spec = current(args, slug)
        if args.command == 'sync':
            result = catalog.sync(args.cache, spec)
        elif args.command == 'check':
            catalog.check_inputs(args.cache, spec)
            catalog.scene_for(slug, spec)
            result = dict(recipe=catalog.recipe(slug, spec))
        else:
            action = {'build': build, 'shots': shots, 'approve': approve}
            result = action[args.command](args, slug, spec)
        return dict(ok=True, slug=slug, **result)
    except Exception as exc:
        return dict(ok=False, slug=slug, error=f'{type(exc).__name__}: {exc}')
