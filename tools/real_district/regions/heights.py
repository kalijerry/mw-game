"""制图高度的采用规则、来源统计和逐栋遮蔽验证。"""
from collections import Counter
from statistics import mean

from .height_context import ContextModel, audit_context, shapes_for
from .height_context_geometry import district_window
from .height_evidence import correction, corrections, footprint, metres
from .height_model import Neighbors, Shape


ESTIMATES = {'manual_estimate', 'floor_count', 'neighbor', 'context_height', 'footprint_width'}
MIN_CALIBRATION_NEIGHBORS = 6


def corrected(evidence):
    height, floors = evidence['height_m'], evidence['floors']
    if height is None:
        return dict(method='floor_count', confidence='medium', height_m=4 * floors + 1,
                    floors=floors, evidence=evidence)
    method, confidence = {'measured': ('measured', 'high'),
                          'documented': ('documented_height', 'medium'),
                          'estimate': ('manual_estimate', 'low')}[evidence['kind']]
    return dict(method=method, confidence=confidence, height_m=max(3, round(height)),
                floors=floors, evidence=evidence)


def choose(key, shape, renders, manual, neighbors):
    if manual:
        return corrected(manual)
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


def split_renders(renders, fingerprints):
    # 以轮廓摘要固定分组。门槛只看校准集，留出轮廓也不参加校准预测。
    training, held_out = {}, {}
    for key, height in renders.items():
        group = held_out if int(fingerprints[key], 16) % 5 == 0 else training
        group[key] = height
    return training, held_out


def evaluate(shapes, renders, fingerprints):
    training, held_out = split_renders(renders, fingerprints)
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


def extend_fallback(row, supplemental, context_run):
    key = row['id']
    if key in supplemental:
        try:
            evidence = correction(supplemental[key], row['footprint_sha256'], key)
        except ValueError:
            row['supplemental_status'] = 'invalid_or_stale'
        else:
            override = corrected(evidence)
            row.update(override, supplemental_method=override['method'], supplemental_status='accepted')
            row['method'] = 'supplemental_override'
            return
    if context_run is None:
        row['context_status'] = 'context_unavailable'
        return
    model, shapes, enabled = context_run
    shape = shapes.get(key)
    prediction, status = model.predict(key, shape, row['baseline_m'])
    if shape:
        row['context_footprint'] = dict(footprint_sha256=shape.fingerprint,
                                        center=[round(shape.x, 3), round(shape.z, 3)],
                                        short_side_m=round(shape.width, 3), area_m2=round(shape.area, 3))
    row['context_status'] = status
    if prediction:
        if prediction['mode'] in enabled:
            row.update(method='context_height', height_m=prediction['height_m'], context=prediction)
        else:
            row['context_status'] = 'calibration_rejected'


def resolve(buildings, manifest, *, context=None):
    """返回保留原轮廓编号和排序的生成输入，以及可复核的米制报告。"""
    reserved = set(manifest.get('reserve', {}))
    geometries, shapes, fingerprints, renders, raw = {}, {}, {}, {}, {}
    bounds = district_window(manifest).bounds
    for plot in buildings:
        key = plot['id']
        polygon, fingerprints[key] = footprint(plot)
        geometries[key] = polygon
        shapes[key] = Shape.of(polygon, bounds)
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
    supplemental = manifest.get('supplemental_heights', {})
    if not isinstance(supplemental, dict):
        raise ValueError('建筑补充高度须按轮廓编号登记')
    unused_supplemental = set(supplemental)
    context_run, ctx_calibration, ctx_cases = None, {}, {}
    if context is not None:
        full_shapes, outside = shapes_for(geometries, shapes, context)
        training, held_out = split_renders(renders, fingerprints)
        old_model = Neighbors(shapes, training if enabled else {})
        ctx_enabled, ctx_gate, ctx_holdout, ctx_calibration, ctx_cases = audit_context(
            shapes, full_shapes, training, held_out, outside, old_model)
        context_renders = {key: height for key, height in renders.items() if key not in manual}
        context_run = ContextModel(full_shapes, context_renders, outside), full_shapes, ctx_enabled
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
            if row['method'] == 'footprint_width':
                row['prior_method'] = 'footprint_width'
                if context is not None:
                    row['restored_context_footprint'] = key in context.restored
                extend_fallback(row, supplemental, context_run)
                unused_supplemental.discard(key)
            if key in cases:
                row['holdout'] = cases[key]
            if key in calibration:
                row['calibration'] = calibration[key]
            results.append(dict(plot, height=row['height_m'], floors=row['floors'],
                                height_source=row['method']))
        report_rows.append(row)
        if key in ctx_calibration:
            row['context_calibration'] = ctx_calibration[key]
        if key in ctx_cases:
            row['context_holdout'] = ctx_cases[key]
    counts = Counter(row['method'] for row in report_rows)
    measured = counts['measured']
    source = counts['render_height'] + counts['documented_height']
    estimated = sum(counts[method] for method in ESTIMATES)
    independent = Counter(row['supplemental_method'] for row in report_rows
                          if row['method'] == 'supplemental_override')
    measured += independent['measured']
    source += independent['documented_height']
    estimated += sum(independent[method] for method in ESTIMATES)
    summary = dict(footprints=len(buildings), reserved=counts['reserved'], measured=measured,
                   source=source, estimated=estimated,
                   missing_render_height=len(buildings) - counts['reserved'] - len(renders),
                   by_method=dict(sorted(counts.items())), calibration=gate, holdout=validation)
    if supplemental:
        summary['supplemental'] = dict(by_method=dict(sorted(independent.items())),
                                       unused={key: 'higher_priority' if key in fingerprints else 'unknown_footprint'
                                               for key in sorted(unused_supplemental)})
    if context is not None:
        statuses = Counter(row['context_status'] for row in report_rows if 'context_status' in row)
        summary['context'] = dict(calibration=ctx_gate, holdout=ctx_holdout,
                                  restored_footprints=len(context.restored), outside_samples=len(outside),
                                  by_status=dict(sorted(statuses.items())))
    return results, dict(schema=1, summary=summary, buildings=report_rows)
