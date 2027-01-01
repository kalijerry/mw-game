"""在测绘栅格内寻找稳定屋面，估算混合轮廓中占主体的高度。"""
import numpy as np
from shapely import contains_xy

from .review import checked_plots, compare, held_out
from ..regions.height_evidence import footprint


def sample_core(shape, values, affine, inset):
    core = shape.buffer(-inset)
    if core.is_empty:
        return np.array([]), 0, 0
    west, south, east, north = core.bounds
    i, j = (~affine) @ (west, north)
    k, l = (~affine) @ (east, south)
    i, j = max(0, np.floor(i).astype(int)), max(0, np.floor(j).astype(int))
    k, l = min(values.shape[1], int(np.ceil(k))), min(values.shape[0], int(np.ceil(l)))
    yy, xx = np.mgrid[j:l, i:k]
    x, y = affine @ (xx + .5, yy + .5)
    whole = contains_xy(core, x, y)
    elevations = values[j:l, i:k][whole].compressed()
    valid = np.isfinite(elevations) & (elevations >= 2) & (elevations <= 320)
    return elevations[valid], int(whole.sum()), core.area


def estimate_core(shape, values, affine):
    resolution = affine.a
    if not (.25 <= resolution <= 1 and affine.b == affine.d == 0 and affine.e == -resolution):
        raise ValueError('稳定屋面估算要求 0.25 至 1 米北向栅格')
    inner, count, area = sample_core(shape, values, affine, 2 * resolution)
    outer, outer_count, outer_area = sample_core(shape, values, affine, resolution)
    detail = dict(core_cells=len(inner), shell_cells=len(outer),
                  core_coverage=round(count * resolution**2 / area, 3) if area else 0)
    if (len(inner) < 12 or count * resolution**2 < .7 * area
            or outer_count * resolution**2 < .7 * outer_area):
        return dict(detail, reason='roof_core_too_small')
    if len(inner) < .85 * count or len(outer) < .85 * outer_count:
        return dict(detail, reason='roof_core_height_gaps')
    height = float(np.median(inner))
    tolerance = max(1.5, .10 * height)
    core_support = float(np.mean(np.abs(inner - height) <= tolerance))
    outer_support = float(np.mean(np.abs(outer - height) <= tolerance))
    detail.update(height_m=round(height, 2), core_support=round(core_support, 3),
                  shell_support=round(outer_support, 3))
    if (core_support < .85 or outer_support < .75
            or abs(float(np.median(outer)) - height) > tolerance / 2):
        return dict(detail, reason='multiple_roof_bands')
    return dict(detail, reason='accepted')


def review_core(buildings, report, project, values, affine, source):
    audit, controls, candidates = {}, [], {}
    for plot, row in checked_plots(buildings, report):
        eligible = row['method'] == 'footprint_width'
        if not eligible and not held_out(row):
            continue
        geometry, digest = footprint(plot)
        border = any(abs(bound) >= 249.999 for bound in geometry.bounds)
        detail = (dict(reason='roof_near_selection_edge') if border
                  else estimate_core(project(geometry), values, affine))
        key = row['id']
        accepted = detail['reason'] == 'accepted'
        if eligible:
            audit[key] = detail
            if accepted and round(detail['height_m']) != row['height_m']:
                candidates[key] = dict(footprint_sha256=digest, kind='estimate',
                                       height_m=detail['height_m'], reference=f'{source}/roof_core')
            elif accepted:
                detail['reason'] = 'same_rendered_height'
        elif accepted:
            controls.append((detail['height_m'] - row['height_m'],
                             row['baseline_m'] - row['height_m']))
    control = compare(controls)
    qualified = control['samples'] >= 8 and control['mae_m'] <= .8 * control['baseline_mae_m']
    if not qualified:
        for key in candidates:
            audit[key]['reason'] = 'roof_core_control_not_qualified'
        candidates.clear()
    return candidates, dict(plots=audit, control=control)
