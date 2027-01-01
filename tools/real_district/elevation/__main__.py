"""获取、锁定并离线核对独立楼高依据。"""
from argparse import ArgumentParser
from pathlib import Path

from ..production.catalog import load
from ..production.storage import file_hash, read, write
from ..regions.vectors import extract
from . import snapshot
from .providers import SOURCES, features
from .review import review


def checked_slug(slug):
    spec = load(slug)
    return slug[:2], spec['center'], spec


def store(path, data):
    if not path.exists():
        write(path, data)
    elif read(path) != data:
        raise ValueError(f'输出已存在且内容不同，请另设输出位置 {path}')


def fetch(args):
    args.cache.mkdir(parents=True, exist_ok=True)
    for slug in args.slugs:
        region, center, _ = checked_slug(slug)
        if region == 'tw':
            from .permits import fetch as fetch_permits
            fetch_permits(args.cache)
            continue
        if region not in SOURCES:
            raise ValueError(f'未登记独立矢量来源 {region}')
        path = args.cache / (slug + '.json')
        if path.exists():
            snapshot.read(read(path), region, center)
        else:
            write(path, snapshot.fetch(region, center))


def fetch_raster(args):
    from .grids import fetch_cn, fetch_gb

    args.cache.mkdir(parents=True, exist_ok=True)
    for slug in args.slugs:
        region, center, _ = checked_slug(slug)
        if region == 'cn':
            fetch_cn(args.cache, slug)
        elif region == 'gb':
            fetch_gb(args.cache, slug, center)
        else:
            raise ValueError(f'未登记独立栅格来源 {region}')


def match_raster(cache, slug, center, buildings, report):
    from .grids import height_grid
    from .raster_review import review_raster

    return review_raster(buildings, report, center, *height_grid(cache, slug, center))


def match_vector(cache, slug, region, center, buildings, report):
    path = cache / (slug + '.json')
    raw = read(path)
    pages = snapshot.read(raw, region, center)
    candidates = list(features(region, center, pages))
    sha = file_hash(path)
    result, detail = review(buildings, report, candidates, f'{SOURCES[region]}@{sha}')
    detail.update(snapshot_sha256=sha, retrieved_utc=raw['retrieved_utc'])
    return result, detail


def match_permits(cache, center, buildings, report):
    from .permits import features as permits, read_lock

    lock = read_lock(cache)
    result, detail = review(buildings, report, list(permits(cache, center)), f"tw_city_permits@{lock['sha256']}")
    detail.update(snapshot_sha256=lock['sha256'], retrieved_utc=lock['retrieved_utc'])
    return result, detail


def match(args):
    args.output.mkdir(parents=True, exist_ok=True)
    args.audit.parent.mkdir(parents=True, exist_ok=True)
    by_slug = {site['slug']: site for batch in read(args.prior_audit)['batches'].values() for site in batch}
    audit = {}
    for slug in args.slugs:
        region, center, spec = checked_slug(slug)
        prior = by_slug[slug]
        report_path = Path(prior['path'])
        if file_hash(report_path) != prior['sha256']:
            raise ValueError(f'历史高度报告摘要不符 {slug}')
        old_report = read(report_path)
        data, _ = extract(args.tiles, center, spec)
        buildings = data['buildings']
        if region in SOURCES:
            result, detail = match_vector(args.cache, slug, region, center, buildings, old_report)
        elif region == 'tw' and (args.cache / 'tw-permits.json').exists():
            result, detail = match_permits(args.cache, center, buildings, old_report)
        elif region in {'cn', 'gb'} and args.raster_cache:
            result, detail = match_raster(args.raster_cache, slug, center, buildings, old_report)
        else:
            result, detail = review(buildings, old_report, [], 'unavailable')
            for row in detail['plots'].values():
                row['reason'] = 'no_verified_source'
            detail['reasons'] = {'no_verified_source': len(detail['plots'])}
        store(args.output / (slug + '.json'), result)
        audit[slug] = detail
    store(args.audit, audit)


def main():
    parser = ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True)
    command = commands.add_parser('fetch', help='显式联网锁定矢量来源')
    command.set_defaults(run=fetch)
    command.add_argument('--cache', type=Path, required=True)
    command.add_argument('slugs', nargs='+')
    command = commands.add_parser('fetch-raster', help='显式联网锁定栅格来源')
    command.set_defaults(run=fetch_raster)
    command.add_argument('--cache', type=Path, required=True)
    command.add_argument('slugs', nargs='+')
    command = commands.add_parser('match', help='离线输出校正及核对结果')
    command.set_defaults(run=match)
    command.add_argument('--cache', type=Path, required=True)
    command.add_argument('--raster-cache', type=Path)
    command.add_argument('--tiles', type=Path, required=True)
    command.add_argument('--prior-audit', type=Path, required=True)
    command.add_argument('--output', type=Path, required=True)
    command.add_argument('--audit', type=Path, required=True)
    command.add_argument('slugs', nargs='+')
    args = parser.parse_args()
    args.run(args)


if __name__ == '__main__':
    main()
