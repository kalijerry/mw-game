"""逐栋重查仍用轮廓宽度估高的建筑，并保留上轮已采用的证据。"""
import json
from argparse import ArgumentParser
from pathlib import Path
from types import SimpleNamespace

from ..production import jobs
from ..production.storage import file_hash, read, write
from ..regions.heights import resolve
from ..regions.vectors import extract
from . import snapshot
from .geometry import geographic
from .grouped import review_groups
from .providers import SOURCES, features
from .review import review


def gb_method(cache, slug, center, buildings, report):
    from rasterio.warp import transform_geom
    from shapely.geometry import mapping, shape
    from .grids import height_grid
    from .roof_core import review_core

    grid, crs, affine, source = height_grid(cache, slug, center)

    def project(geometry):
        return shape(transform_geom('EPSG:4326', crs, mapping(geographic(geometry, center))))

    return review_core(buildings, report, project, grid, affine, source)


def collect(args, slug, center, buildings, report):
    region = slug.split('_')[0]
    if region in SOURCES and args.vectors:
        path = args.vectors / f'{slug}.json'
        candidates = list(features(region, center, snapshot.read(read(path), region, center)))
        source = f'{SOURCES[region]}_group@{file_hash(path)}'
        evidence, audit = review_groups(buildings, report, candidates, source)
        methods = {'grouped': audit}
        if region == 'hk' and args.hk_model:
            from .dominant import review_roofs
            from .hk_model import features as hk_features, verify_cache

            model = list(hk_features(args.hk_model, center))
            source = f'hk_roof_agreement@{file_hash(path)}+{verify_cache(args.hk_model)}'
            dominant, methods['dominant_roof'] = review_roofs(
                buildings, report, candidates, model, source)
            dominant.update(evidence)
            evidence = dominant
        return evidence, methods
    if region == 'tw' and args.taipei:
        from .taipei import features as taipei_features, verify_cache

        source = f'tw_city_model_2025@{verify_cache(args.taipei)}'
        candidates = list(taipei_features(args.taipei, center))
        documented, single = review(buildings, report, candidates, source)
        groups, grouped = review_groups(buildings, report, candidates, source)
        groups.update(documented)
        return groups, {'model_height': single, 'grouped': grouped}
    if region == 'gb' and args.raster:
        evidence, audit = gb_method(args.raster, slug, center, buildings, report)
        return evidence, {'raster_core': audit}
    if region == 'cn' and args.cn_model:
        from .cn_model import features as cn_features, source, validate

        candidates = list(cn_features(args.cn_model, center))
        evidence, audit = review(buildings, report, candidates, source(args.cn_model))
        control = validate(buildings, report, candidates)
        audit['control'] = control
        if control['samples'] < 5 or control['mae_m'] >= control['baseline_mae_m']:
            for key in evidence:
                audit['plots'][key]['reason'] = 'model_control_not_qualified'
            evidence.clear()
        for row in evidence.values():
            row['kind'] = 'estimate'
        return evidence, {'building_model': audit}
    return {}, {}


def compatible(slug, spec, data, prior, previous, added):
    evidence = previous | added
    new_spec = dict(spec, supplemental_heights=evidence)
    _, report = resolve(data['buildings'], new_spec, context=data['height_context'])
    before = {row['id']: row for row in prior['buildings']}
    unused = report['summary'].get('supplemental', {}).get('unused', {})
    if unused:
        raise ValueError(f'保留证据或新增证据未被生产使用 {slug}')
    for row in report['buildings']:
        key = row['id']
        if key in added:
            if row['method'] != 'supplemental_override' or row['evidence']['reference'] != added[key]['reference']:
                raise ValueError(f'新增证据未生效 {slug}/{key}')
        elif row != before[key]:
            raise ValueError(f'现有高度结果已改变 {slug}/{key}')


def run(args):
    previous = args.previous_work.parent / 'evidence'
    all_plots = read(args.prior_audit)['plots']
    sites = sorted({row['slug'] for row in all_plots})
    audit = {}
    for slug in sites:
        spec = jobs.current(SimpleNamespace(work=args.previous_work), slug)
        data, _ = extract(args.tiles, spec['center'], spec, height_context=True)
        _, prior = resolve(data['buildings'], spec, context=data['height_context'])
        selected = {row['id']: row for row in all_plots if row['slug'] == slug
                    and row['method'] == 'footprint_width'}
        remaining = {row['id']: row['footprint_sha256'] for row in prior['buildings']
                     if row['method'] == 'footprint_width'}
        if remaining != {key: row['fingerprint'] for key, row in selected.items()}:
            raise ValueError(f'剩余轮廓或摘要已改变 {slug}')
        old = read(previous / f'{slug}.json')
        added, methods = collect(args, slug, spec['center'], data['buildings'], prior)
        if added.keys() & old.keys() or not added.keys() <= remaining.keys():
            raise ValueError(f'新增证据越出上轮回退范围 {slug}')
        compatible(slug, spec, data, prior, old, added)
        target_rows = {}
        for key, row in selected.items():
            attempts = {method: info['plots'][key] for method, info in methods.items()}
            target_rows[key] = dict(row, status='accepted' if key in added else 'retained',
                                    attempts=attempts, correction=added.get(key))
        audit[slug] = dict(prior_evidence=len(old), accepted=len(added), plots=target_rows,
                           controls={m: data['control'] for m, data in methods.items()})
        print(json.dumps(dict(slug=slug, checked=len(remaining), previous=len(old),
                              accepted=len(added)), ensure_ascii=False), flush=True)
        args.output.mkdir(parents=True, exist_ok=True)
        save(args.output / f'{slug}.json', old | added)
    save(args.audit, audit)


def save(path, payload):
    if not path.exists():
        write(path, payload)
    elif read(path) != payload:
        raise ValueError(f'既有结果需要保留，请另设路径 {path}')


def main():
    parser = ArgumentParser(description=__doc__)
    for flag in ('tiles', 'prior-audit', 'previous-work', 'output', 'audit'):
        parser.add_argument(f'--{flag}', type=Path, required=True)
    for flag in ('vectors', 'taipei', 'raster', 'hk-model', 'cn-model'):
        parser.add_argument(f'--{flag}', type=Path)
    run(parser.parse_args())


if __name__ == '__main__':
    main()
