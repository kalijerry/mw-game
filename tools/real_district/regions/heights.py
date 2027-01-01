"""制图高度的采用规则、来源统计和逐栋遮蔽验证。"""
from collections import Counter
from statistics import mean

from .height_evidence import corrections, footprint, metres
from .height_model import Neighbors, Shape


ESTIMATES = {'manual_estimate', 'floor_count', 'neighbor', 'footprint_width'}
MIN_CALIBRATION_NEIGHBORS = 6


def choose(key, shape, renders, manual, neighbors):
    if manual:
        height, floors = manual['height_m'], manual['floors']
        if height is None:
            return dict(method='floor_count', confidence='medium', height_m=4 * floors + 1,
                        floors=floors, evidence=manual)
        method = {'measured': 'measured', 'documented': 'documented_height',
                  'estimate': 'manual_estimate'}[manual['kind']]
        confidence = {'measured': 'high', 'documented_height': 'medium',
                      'manual_estimate': 'low'}[method]
        return dict(method=method, confidence=confidence, height_m=max(3, round(height)),
                    floors=floors, evidence=manual)
    if key in renders:
        return dict(method='render_height', confidence='medium',
                    height_m=round(renders[key]), floors=None)
    height, support = neighbors.predict(key, shape)
    return dict(method='neighbor' if support else 'footprint_width', confidence='low',
                height_m=height, floors=None,
                neighbors=[dict(id=other, height_m=h) for other, h in support])


def score(rows):
    count = len(rows)
    if not count:
        return dict(samples=0, mae_m=None, bias_m=None, baseline_mae_m=None)
    return dict(samples=count,
                mae_m=round(mean(abs(r['error_m']) for r in rows), 3),
                bias_m=round(mean(r['error_m'] for r in rows), 3),
                baseline_mae_m=round(mean(abs(r['baseline_error_m']) for r in rows), 3))


def compare(shapes, expected, model=None):
    cases = {}
    for key, reference in expected.items():
        shape = shapes[key]
        height, support = model.predict(key, shape) if model else (shape.fallback, [])
        cases[key] = dict(height_m=height, baseline_m=shape.fallback, expected_m=reference,
                          error_m=height - reference, baseline_error_m=shape.fallback - reference,
                          neighbors=[other for other, _ in support])
    return cases, dict(overall=score(list(cases.values())),
                       neighbor=score([r for r in cases.values() if r['neighbors']]))


def evaluate(shapes, renders, fingerprints):
    # 以轮廓摘要固定分组。门槛只看校准集，留出轮廓也不参加校准预测。
    training, held_out = {}, {}
    for key, height in renders.items():
        group = held_out if int(fingerprints[key], 16) % 5 == 0 else training
        group[key] = height
    model = Neighbors(shapes, training)
    calibration, trial = compare(shapes, training, model)
    neighbor = trial['neighbor']
    enabled = (neighbor['samples'] >= MIN_CALIBRATION_NEIGHBORS
               and neighbor['mae_m'] < neighbor['baseline_mae_m'])
    cases, validation = compare(shapes, held_out, model if enabled else None)
    validation.update(reference='render_height', protocol='footprint_sha256_modulo_5')
    gate = dict(enabled=enabled, minimum_neighbor_samples=MIN_CALIBRATION_NEIGHBORS,
                reference='render_height', protocol='leave_one_training_footprint_out',
                **trial)
    return enabled, calibration, gate, cases, validation


def resolve(buildings, manifest):
    """返回保留原轮廓编号和排序的生成输入，以及可复核的米制报告。"""
    reserved = set(manifest.get('reserve', {}))
    shapes, fingerprints, renders, raw = {}, {}, {}, {}
    for plot in buildings:
        key = plot['id']
        polygon, fingerprints[key] = footprint(plot)
        shapes[key] = Shape.of(polygon)
        raw[key] = plot.get('render_height', plot.get('height'))
        if key not in reserved and metres(raw[key], float('inf')) and raw[key] > 5:
            renders[key] = raw[key]
    manual = corrections(manifest, fingerprints)
    donors = dict(renders)
    for key, row in manual.items():
        donors.pop(key, None)
        if row['kind'] in ('measured', 'documented') and row['height_m'] is not None:
            donors[key] = row['height_m']
    enabled, calibration, gate, cases, validation = evaluate(shapes, renders, fingerprints)
    model = Neighbors(shapes, donors if enabled else {})
    results, report_rows = [], []
    for plot in buildings:
        key = plot['id']
        shape = shapes[key]
        row = dict(id=key, footprint_sha256=fingerprints[key],
                   center=[round(shape.x, 3), round(shape.z, 3)],
                   input_render_height_m=raw[key], baseline_m=shape.fallback)
        if key in reserved:
            row.update(method='reserved', confidence=None, height_m=None)
            results.append(plot)
        else:
            row.update(choose(key, shape, renders, manual.get(key), model))
            if key in cases:
                row['holdout'] = cases[key]
            if key in calibration:
                row['calibration'] = calibration[key]
            results.append(dict(plot, height=row['height_m'], floors=row['floors'],
                                height_source=row['method']))
        report_rows.append(row)
    counts = Counter(row['method'] for row in report_rows)
    measured = counts['measured']
    source = counts['render_height'] + counts['documented_height']
    estimated = sum(counts[method] for method in ESTIMATES)
    summary = dict(footprints=len(buildings), reserved=counts['reserved'], measured=measured,
                   source=source, estimated=estimated,
                   missing_render_height=len(buildings) - counts['reserved'] - len(renders),
                   by_method=dict(sorted(counts.items())), calibration=gate, holdout=validation)
    return results, dict(schema=1, summary=summary, buildings=report_rows)
