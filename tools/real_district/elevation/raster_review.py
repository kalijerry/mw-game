"""保留像元空间分辨率，按完整楼体内部采样并报告时相和误差限制。"""
from collections import Counter
from math import ceil, floor

import numpy as np
from rasterio.warp import transform_geom
from shapely import box, intersection
from shapely.geometry import mapping, shape

from ..regions.height_evidence import footprint
from .geometry import geographic
from .review import compare, checked_plots, held_out


def estimate(plot, grid, affine):
    resolution = affine.a
    if resolution <= 0 or affine.b != 0 or affine.d != 0 or affine.e != -resolution:
        raise ValueError('楼高栅格必须为北向方形像元')
    # 一米像元排除楼边，十米像元排除邻屋混合像元。
    interior = plot.buffer(-.5) if resolution == 1 else plot
    if interior.is_empty:
        return dict(reason='no_interior_cells')
    min_x, min_y, max_x, max_y = interior.bounds
    left, top = (~affine) @ (min_x, max_y)
    right, bottom = (~affine) @ (max_x, min_y)
    i0, j0, i1, j1 = floor(left), floor(top), ceil(right), ceil(bottom)
    if min(i0, j0) < 0 or i1 > grid.shape[1] or j1 > grid.shape[0]:
        return dict(reason='outside_grid')
    yy, xx = np.mgrid[j0:j1, i0:i1]
    x, y = affine @ (xx, yy)
    cells = box(x, y - resolution, x + resolution, y)
    overlap = intersection(cells, interior)
    clean = np.asarray([g.area for g in overlap.flat]).reshape(xx.shape) >= .9 * resolution**2
    section = grid[j0:j1, i0:i1][clean]
    count = len(section)
    details = dict(cells=count, covered=round(count * resolution**2 / interior.area, 3))
    if count < (3 if resolution >= 10 else 9) or details['covered'] < .35:
        return dict(details, reason='insufficient_interior_cells')
    values = np.asarray(section.compressed(), dtype=float)
    values = values[np.isfinite(values) & (values >= 2) & (values <= 320)]
    if len(values) < .9 * count:
        return dict(details, reason='height_gaps', valid_cells=len(values))
    low, mid, high = np.percentile(values, [10, 50, 90])
    details.update(height_m=round(float(mid), 3), height_spread_m=round(float(high-low), 3))
    if high - low > max(3, mid * .25):
        return dict(details, reason='mixed_heights')
    return dict(details, reason='accepted')


def review_raster(buildings, old_report, center, grid, crs, affine, source):
    result, audit, control = {}, {}, []
    for plot, prior in checked_plots(buildings, old_report):
        if prior['method'] != 'footprint_width' and not held_out(prior):
            continue
        local, digest = footprint(plot)
        key = plot['id']
        projected = shape(transform_geom('EPSG:4326', crs, mapping(geographic(local, center))))
        detail = estimate(projected, grid, affine)
        if prior['method'] == 'footprint_width':
            audit[key] = dict(detail, prior_m=prior['height_m'])
            if detail['reason'] == 'accepted':
                result[key] = dict(footprint_sha256=digest, kind='estimate',
                                   height_m=detail['height_m'], reference=source)
                audit[key].update(result[key], confidence='low')
        elif detail['reason'] == 'accepted':
            control.append((detail['height_m'] - prior['height_m'], prior['baseline_m'] - prior['height_m']))
    return result, dict(reasons=dict(Counter(row['reason'] for row in audit.values())),
                        control_reference='render_height', control=compare(control), plots=audit)
