"""按完整足迹、尺度与局部支持估高，按现有图层做独立校验。"""
from collections import Counter, defaultdict
from dataclasses import dataclass
from math import floor, hypot, log
from statistics import median

from shapely.geometry.base import BaseGeometry

from .height_evidence import geometry_digest


RADIUS = 200
MIN_CALIBRATION = 8
MODES = ('consensus', 'lower_band')


@dataclass(frozen=True)
class ContextShape:
    x: float
    z: float
    width: float
    area: float
    fill: float
    fingerprint: str
    geometry: BaseGeometry

    @classmethod
    def of(cls, geometry):
        rect = geometry.minimum_rotated_rectangle
        if rect.area <= 0:
            return None
        points = list(rect.exterior.coords)
        width = min(hypot(x-u, z-v) for (x, z), (u, v) in zip(points, points[1:]))
        center = geometry.centroid
        return cls(center.x, center.y, width, geometry.area, geometry.area / rect.area,
                   geometry_digest(geometry), geometry)

    @property
    def bucket(self):
        return floor(self.x / RADIUS), floor(self.z / RADIUS)


class ContextModel:
    def __init__(self, shapes, heights, outside):
        self.grid = defaultdict(list)
        for key, shape in shapes.items():
            if key in heights:
                self.grid[shape.bucket].append((key, shape, heights[key], 'render_height'))
        for key, (shape, height) in outside.items():
            self.grid[shape.bucket].append((key, shape, height, 'outside_render_height'))

    def predict(self, key, shape, baseline):
        if shape is None:
            return None, 'incomplete_footprint'
        bx, bz = shape.bucket
        nearby = []
        for x in range(bx - 1, bx + 2):
            for z in range(bz - 1, bz + 2):
                for other, sample, height, source in self.grid.get((x, z), ()):
                    if other == key or sample.fingerprint == shape.fingerprint:
                        continue
                    distance = hypot(sample.x - shape.x, sample.z - shape.z)
                    width = abs(log(sample.width / shape.width))
                    area = abs(log(sample.area / shape.area))
                    fill = abs(sample.fill - shape.fill)
                    if distance <= RADIUS and width <= log(2.4) and area <= log(4) and fill <= 0.35:
                        rank = distance / RADIUS + width + area / 2 + fill
                        nearby.append((rank, other, sample, height, distance, source))
        nearest, footprints = [], set()
        for row in sorted(nearby, key=lambda item: item[:2]):
            sample = row[2]
            if sample.fingerprint in footprints or (
                    shape.geometry.intersects(sample.geometry)
                    and shape.geometry.intersection(sample.geometry).area >= 0.5 * min(shape.area, sample.area)):
                continue
            footprints.add(sample.fingerprint)
            nearest.append(row)
            if len(nearest) == 12:
                break
        if len(nearest) < 4:
            return None, 'insufficient_samples'
        heights = sorted(row[3] for row in nearest)
        middle = median(heights)
        tolerance = min(12, max(4, middle * 0.3))
        support = [row for row in nearest if abs(row[3] - middle) <= tolerance]
        mode = 'consensus'
        if len(support) < max(4, len(nearest) // 2 + 1):
            mode = 'lower_band'
            # 楼高混合时，只尝试证据集中、距离更近的低层楼群。另行按地区校准。
            lower = median(heights[:max(4, len(heights) // 2)])
            support = [row for row in nearest if abs(row[3] - lower) <= max(3, lower * 0.2)
                       and row[4] <= 110]
            if len(support) < 4 or min(row[4] for row in support) > 55:
                return None, 'height_disagreement'
        cap = max(baseline + 10, baseline * 2)
        inferred = median(row[3] for row in support)
        if inferred > (cap if mode == 'lower_band' else 2 * cap):
            return None, 'height_out_of_range'
        height = round(min(cap, max(5, inferred)))
        if height == baseline:
            return None, 'matches_baseline'
        evidence = [dict(id=other, footprint_sha256=sample.fingerprint, height_m=h,
                         distance_m=round(distance, 2), center=[round(sample.x, 3), round(sample.z, 3)],
                         source=source)
                    for _, other, sample, h, distance, source in support]
        return dict(height_m=height, mode=mode, support=evidence, candidates=len(nearest),
                    consensus_m=inferred, cap_m=cap), 'accepted'


def shapes_for(geometries, old_shapes, context):
    shapes, outside = {}, {}
    for key, geometry in geometries.items():
        full = context.restored.get(key) if old_shapes[key].clipped else geometry
        if full is not None and (shape := ContextShape.of(full)):
            shapes[key] = shape
    for key, (geometry, height) in context.outside.items():
        if shape := ContextShape.of(geometry):
            outside[key] = shape, height
    return shapes, outside


def cases_for(expected, baseline, shapes, model, old_model, enabled=MODES):
    cases = {}
    for key, reference in expected.items():
        old, support = old_model.predict(key, baseline[key])
        if support:
            cases[key] = dict(height_m=old, old_height_m=old, expected_m=reference,
                              status='old_neighbor')
            continue
        prediction, status = model.predict(key, shapes.get(key), old)
        mode = prediction['mode'] if prediction else None
        if mode and mode not in enabled:
            status = 'calibration_rejected'
        cases[key] = dict(height_m=prediction['height_m'] if status == 'accepted' else old,
                          mode=mode,
                          old_height_m=old, expected_m=reference, status=status)
    return cases


def context_score(cases):
    samples = len(cases)
    mae, bias, old_mae = None, None, None
    if samples:
        errors = [row['height_m'] - row['expected_m'] for row in cases]
        mae = round(sum(map(abs, errors)) / samples, 3)
        bias = round(sum(errors) / samples, 3)
        old_mae = round(sum(abs(r['old_height_m'] - r['expected_m']) for r in cases) / samples, 3)
    return dict(samples=samples, mae_m=mae, bias_m=bias, old_mae_m=old_mae)


def report_cases(cases):
    rows = list(cases.values())
    return dict(overall=context_score(rows), context=context_score([r for r in rows if r['status'] == 'accepted']),
                by_mode={mode: context_score([r for r in rows if r['status'] == 'accepted' and r['mode'] == mode])
                         for mode in MODES},
                by_status=dict(sorted(Counter(r['status'] for r in rows).items())))


def audit_context(old_shapes, shapes, training, held_out, outside, old_model):
    model = ContextModel(shapes, training, outside)
    calibration = cases_for(training, old_shapes, shapes, model, old_model)
    gate = report_cases(calibration)
    enabled = {mode for mode, accepted in gate['by_mode'].items()
               if accepted['samples'] >= MIN_CALIBRATION and accepted['mae_m'] < accepted['old_mae_m']}
    gate.update(enabled=sorted(enabled), minimum_samples=MIN_CALIBRATION,
                protocol='leave_one_training_footprint_out', reference='render_height')
    held_out_cases = cases_for(held_out, old_shapes, shapes, model, old_model, enabled)
    holdout = report_cases(held_out_cases)
    holdout.update(protocol='footprint_sha256_modulo_5', reference='render_height')
    return enabled, gate, holdout, calibration, held_out_cases
