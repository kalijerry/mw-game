"""只为估高恢复选区外轮廓；生成轮廓和对应摘要仍用选区内几何。"""
from dataclasses import dataclass

from shapely import STRtree, set_precision, union_all
from shapely.geometry import Polygon, box

from .height_evidence import geometry_digest, metres


CONTEXT_HALO = 240


def district_window(manifest):
    extent = manifest.get('extent_m', [500, 500])
    if (not isinstance(extent, (tuple, list)) or len(extent) != 2
            or any(type(side) is not int or not 2 <= side <= 500 or side % 2 for side in extent)):
        raise ValueError('东西宽和南北长须为 2 至 500 米的偶数')
    x, z = (side // 2 for side in extent)
    return box(-x, -z, x, z)


def polygons(geometry):
    if geometry.is_empty:
        return
    if geometry.geom_type == 'Polygon':
        yield geometry
    else:
        for part in getattr(geometry, 'geoms', ()):
            yield from polygons(part)


@dataclass(frozen=True)
class ContextGeometry:
    restored: dict
    outside: dict


def height_context_for(plots, pieces_by_height, owned, window):
    """忽略在已校验所有权区外缘截断的体块，以及任何触及选区的外围样本。"""
    boundary = union_all([set_precision(piece, 0.001) for piece in owned]).boundary
    selection_boundary = window.boundary
    restored, outside, conflicting = {}, {}, set()
    by_height = {}
    for height, pieces in pieces_by_height.items():
        merged = union_all(pieces, grid_size=0.001)
        full = [polygon for polygon in polygons(merged)
                if polygon.area >= 8 and polygon.distance(boundary) > 0.002]
        local = [polygon for polygon in full if polygon.intersects(window)]
        by_height[height] = STRtree(local), local
        if metres(height) and height > 5:
            for polygon in full:
                if not polygon.intersects(window):
                    identifier = geometry_digest(polygon)
                    if identifier in outside and outside[identifier][1] != height:
                        conflicting.add(identifier)
                    outside[identifier] = polygon, height
    for plot in plots:
        polygon = Polygon(plot['ring'], plot.get('holes', []))
        if polygon.distance(selection_boundary) > 0.001:
            continue
        tree, candidates = by_height[plot['render_height']]
        matched = [candidates[i] for i in tree.query(polygon)
                   if polygon.intersection(candidates[i]).area >= polygon.area * 0.99]
        if len(matched) == 1 and matched[0].difference(window).area > 0.001:
            restored[plot['id']] = matched[0]
    return ContextGeometry(restored, {key: row for key, row in outside.items() if key not in conflicting})
