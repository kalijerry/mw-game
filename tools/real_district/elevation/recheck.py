"""从已发布的逐栋核对结果继续收集独立楼高资料。"""
from argparse import ArgumentParser
from collections import Counter
import csv
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace

from ..production import catalog, jobs
from ..production.storage import file_hash, read
from ..regions.heights import resolve
from ..regions.vectors import extract
from . import snapshot
from .hk_lidar import GRIDS, SITES as HK_SITES, fetch_indices, lock, review_lidar, selection
from .providers import features
from .review import review
from .survey import compatible, save


PARIS = {'fr', 'fr_tertre'}
PARIS_SOURCE = 'fr_apur'


def fetch_paris(cache, slug):
    center = catalog.load(slug)['center']
    path = cache / f'{slug}-apur.json'
    if path.exists():
        snapshot.read(read(path), PARIS_SOURCE, center)
    else:
        save(path, snapshot.fetch(PARIS_SOURCE, center))


def fetch_sources(args):
    for slug in args.slugs:
        fetch_paris(args.cache, slug)


def fetch_paris_lidar(args):
    from .paris_lidar import fetch

    for slug in args.slugs:
        fetch(args.cache, slug, catalog.load(slug)['center'])


def fetch_osm(args):
    from .osm_levels import fetch

    fetch(args.cache, reported_sites(read(args.baseline)))


def fetch_building_records(args):
    from .building_records import fetch

    fetch(args.cache)


def show_lidar_tiles(args):
    fetch_indices(args.cache)
    for slug in args.slugs:
        _, sources = selection(args.cache, slug, catalog.load(slug)['center'])
        for kind in GRIDS:
            for filename, url in sorted(sources[kind].items()):
                print(args.cache / kind / filename, url, sep='\t')


def lock_lidar(args):
    for slug in args.slugs:
        lock(args.cache, slug, catalog.load(slug)['center'])


def review_paris(cache, slug, center, buildings, report):
    path = cache / f'{slug}-apur.json'
    raw = read(path)
    pages = snapshot.read(raw, PARIS_SOURCE, center)
    candidates = list(features(PARIS_SOURCE, center, pages))
    digest = file_hash(path)
    evidence, audit = review(buildings, report, candidates, f'{PARIS_SOURCE}@{digest}')
    audit.update(snapshot_sha256=digest, retrieved_utc=raw['retrieved_utc'])
    control = audit['control']
    qualified = control['samples'] >= 8 and control['mae_m'] <= .8 * control['baseline_mae_m']
    for key, candidate in list(evidence.items()):
        detail = audit['plots'][key]
        rendered = max(3, round(candidate['height_m']))
        if not qualified or rendered == detail['prior_m']:
            detail['reason'] = ('same_rendered_height' if qualified else 'source_control_not_qualified')
            del evidence[key]
        else:
            candidate['kind'] = detail['kind'] = 'estimate'
            detail['confidence'] = 'low'
    audit['reasons'] = dict(Counter(detail['reason'] for detail in audit['plots'].values()))
    return evidence, audit


def reported_sites(audit):
    rows = audit['buildings']
    sites = {site['slug']: {} for site in audit['sites']}
    for row in rows:
        if row['method'] == 'footprint_width':
            pending = sites[row['slug']]
            if row['id'] in pending:
                raise ValueError(f"重复的待核轮廓 {row['slug']}/{row['id']}")
            pending[row['id']] = row
    return sites


def recheck(args):
    baseline = read(args.baseline)
    audit = {}
    sites = reported_sites(baseline)
    levels = locked_levels(args.osm, sites)
    new_source = checked_records(args.building_records)
    output = args.output / 'evidence'
    output.mkdir(parents=True, exist_ok=True)
    for slug, expected in sorted(sites.items()):
        spec = jobs.current(SimpleNamespace(work=args.previous_work), slug)
        previous = spec.get('supplemental_heights', {})
        data, _ = extract(args.tiles, spec['center'], spec, height_context=True)
        _, prior = resolve(data['buildings'], spec, context=data['height_context'])
        pending = {row['id']: (row['footprint_sha256'], row['height_m'])
                   for row in prior['buildings'] if row['method'] == 'footprint_width'}
        if pending != {key: (row['fingerprint'], row['height_m']) for key, row in expected.items()}:
            raise ValueError(f'待核轮廓与上一轮审计不符 {slug}')
        added, attempt, second_attempt, levels_attempt = {}, {}, {}, {}
        if slug in PARIS and args.paris:
            added, attempt = review_paris(args.paris, slug, spec['center'], data['buildings'], prior)
        if slug in PARIS and args.paris_lidar:
            from .paris_lidar import review_lidar as review_paris_lidar

            roof, second_attempt = review_paris_lidar(
                args.paris_lidar, slug, spec['center'], data['buildings'], prior)
            added = roof | added
        if slug in PARIS and levels:
            from .osm_levels import review_levels
            from .paris_lidar import check

            source = check(args.paris_lidar, slug, spec['center'])
            floor_rows, levels_attempt = review_levels(
                *levels, source, spec['center'], data['buildings'], prior)
            added = floor_rows | added
        if (slug in HK_SITES and args.hk_lidar
                and (args.hk_lidar / f'{slug}-cedd.json').is_file()):
            from .hk_levels import corroborate

            added, attempt = review_lidar(args.hk_lidar, slug, spec['center'], data['buildings'], prior)
            corroborate(args.hk_cadastre / f'{slug}.json', spec['center'], data['buildings'], added, attempt)
        if new_source:
            building_rows, building_audit = review_building_records(
                args, new_source, slug, spec['center'], data['buildings'], prior)
            if building_audit:
                added, attempt = building_rows, building_audit
        gb_attempt = {}
        if args.gb_lidar:
            from .gb_lidar import SITES as GB_SITES
            from .gb_review import review as review_gb

            if slug in GB_SITES:
                added, gb_attempt = review_gb(args.gb_lidar, slug, spec['center'], data['buildings'], prior)
                attempt = gb_attempt
        if added.keys() & previous.keys() or not added.keys() <= expected.keys():
            raise ValueError(f'新增证据越出上轮回退范围 {slug}')
        compatible(slug, spec, data, prior, previous, added)
        save(output / f'{slug}.json', previous | added)
        audit[slug] = dict(accepted=len(added), control=attempt.get('control'),
                           snapshot_sha256=attempt.get('snapshot_sha256'),
                           retrieved_utc=attempt.get('retrieved_utc'),
                           cadastre_sha256=attempt.get('cadastre_sha256'),
                           building_records=attempt.get('building_records'),
                           model_sha256=attempt.get('model_sha256'),
                           lidar_control=second_attempt.get('control'),
                           lidar_snapshot_sha256=second_attempt.get('snapshot_sha256'),
                           lidar_retrieved_utc=second_attempt.get('retrieved_utc'),
                           osm_source=levels[1] if levels_attempt else None,
                           gb_lidar={k: v for k, v in gb_attempt.items() if k != 'plots'} or None,
                           plots={key: audit_row(row, added.get(key), attempt.get('plots', {}).get(key),
                                                 second_attempt.get('plots', {}).get(key),
                                                 levels_attempt.get(key))
                                  for key, row in expected.items()})
    save(args.output / 'recheck.json', dict(baseline_sha256=file_hash(args.baseline), sites=audit))
    export_csv(args.output / 'recheck.csv', audit)


def locked_levels(cache, sites):
    from .osm_levels import load

    return load(cache, sites) if cache else None


def checked_records(cache):
    from .building_records import verify_cache

    return verify_cache(cache) if cache else None


def review_building_records(args, locked, slug, center, buildings, report):
    from .design_notes import review_design
    from .occupancy import DISTRICTS, review_permits

    if slug in DISTRICTS and args.taipei:
        added, audit = review_permits(args.building_records, args.taipei, locked, slug, center, buildings, report)
    elif slug == 'cn_nantou' and 'design-values.json' in locked['files']:
        added, audit = review_design(args.building_records, locked, center, buildings, report)
    else:
        return {}, {}
    audit['building_records'] = locked
    return added, audit


def audit_row(prior, correction, attempt, second_attempt, levels_attempt):
    selected = attempt or second_attempt or dict(reason='no_new_verified_source')
    if correction:
        source = correction['reference'].split('@')[0]
        selected = {'fr_ign_lidar_hd': second_attempt, 'osm_floor': levels_attempt}.get(source, selected)
    return dict(prior, status='accepted' if correction else 'retained',
                new_height_m=max(3, round(correction['height_m'])) if correction else prior['height_m'],
                correction=correction, attempt=selected, paris_lidar_check=second_attempt,
                osm_floor_check=levels_attempt)


def export_csv(path, audit):
    stream = StringIO(newline='')
    writer = csv.writer(stream)
    writer.writerow(['街区', '建筑 ID', '中心 X（米）', '中心 Z（米）', '上轮高度（米）',
                     '重放高度（米）', '状态', '依据类型', '核对结果', '来源', '轮廓 SHA-256'])
    for slug, site in audit.items():
        for key, row in sorted(site['plots'].items()):
            correction = row['correction'] or {}
            writer.writerow([slug, key, row['x'], row['z'], row['height_m'], row['new_height_m'],
                             row['status'], correction.get('kind'), row['attempt']['reason'],
                             correction.get('reference'), row['fingerprint']])
    raw = stream.getvalue().encode('utf-8-sig')
    if path.exists() and path.read_bytes() != raw:
        raise ValueError(f'既有结果需要保留，请另设路径 {path}')
    if not path.exists():
        with TemporaryDirectory(dir=path.parent) as directory:
            temporary = Path(directory) / path.name
            temporary.write_bytes(raw)
            temporary.replace(path)


def main():
    parser = ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True)
    fetch = commands.add_parser('fetch-paris', help='显式联网锁定巴黎建筑测绘资料')
    fetch.add_argument('cache', type=Path)
    fetch.add_argument('slugs', nargs='+', choices=sorted(PARIS))
    fetch.set_defaults(run=fetch_sources)
    paris_lidar = commands.add_parser('fetch-paris-lidar', help='锁定巴黎半米相对高度栅格')
    paris_lidar.add_argument('cache', type=Path)
    paris_lidar.add_argument('slugs', nargs='+', choices=sorted(PARIS))
    paris_lidar.set_defaults(run=fetch_paris_lidar)
    osm = commands.add_parser('fetch-osm', help='锁定原始建筑层数标签')
    osm.add_argument('cache', type=Path)
    osm.add_argument('baseline', type=Path)
    osm.set_defaults(run=fetch_osm)
    records = commands.add_parser('fetch-building-records', help='锁定使用执照和原始建筑定位数据')
    records.add_argument('cache', type=Path)
    records.set_defaults(run=fetch_building_records)
    for name, help_text, action in (
            ('list-lidar', '更新瓦片索引并列出官方瓦片下载地址', show_lidar_tiles),
            ('lock-lidar', '锁定已下载的激光雷达档案', lock_lidar)):
        lidar = commands.add_parser(name, help=help_text)
        lidar.add_argument('cache', type=Path)
        lidar.add_argument('slugs', nargs='+', choices=sorted(HK_SITES))
        lidar.set_defaults(run=action)
    run = commands.add_parser('match', help='离线核对仍按宽度估高的建筑')
    for option in ('baseline', 'previous-work', 'tiles', 'output'):
        run.add_argument(f'--{option}', type=Path, required=True)
    run.add_argument('--paris', type=Path)
    run.add_argument('--paris-lidar', type=Path)
    run.add_argument('--osm', type=Path)
    run.add_argument('--hk-lidar', type=Path)
    run.add_argument('--hk-cadastre', type=Path)
    run.add_argument('--building-records', type=Path)
    run.add_argument('--taipei', type=Path)
    run.add_argument('--gb-lidar', type=Path)
    run.set_defaults(run=recheck)
    args = parser.parse_args()
    if getattr(args, 'hk_lidar', None) and not args.hk_cadastre:
        parser.error('--hk-lidar 需要 --hk-cadastre 地政矢量快照作交叉核对')
    if getattr(args, 'osm', None) and not args.paris_lidar:
        parser.error('--osm 需要 --paris-lidar 雷达栅格核对单层记录')
    args.run(args)


if __name__ == '__main__':
    main()
