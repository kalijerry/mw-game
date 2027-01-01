"""核对同一底图轮廓内、具有近似高度的多个测绘单体。"""
from math import sqrt
from statistics import median

from shapely import STRtree, union_all

from ..regions.height_evidence import footprint
from .geometry import measurements
from .review import checked_plots, compare, held_out


class Groups:
    def __init__(self, features, targets):
        self.features = features
        self.source_shapes = [feature.geometry for feature in features]
        self.sources = STRtree(self.source_shapes)
        self.targets = STRtree(targets)

    def match(self, index, plot):
        hits = [(i, plot.intersection(self.source_shapes[i]).area)
                for i in self.sources.query(plot, predicate='intersects')]
        inside = sorted(i for i, area in hits
                        if area >= 8 and area >= .90 * self.source_shapes[i].area)
        if len(inside) < 2:
            return dict(reason='too_few_parts')
        if any(area >= .10 * plot.area and area >= .30 * self.source_shapes[i].area
               for i, area in hits if i not in inside):
            return dict(reason='crossing_parts')
        shapes = [self.source_shapes[i] for i in inside]
        merged = union_all(shapes)
        quality = measurements(plot, merged)
        detail = dict(components=[self.features[i].feature_id for i in inside],
                      quality={key: round(value, 4) for key, value in quality.items()})
        if (quality['iou'] < .78 or min(quality['plot_cover'], quality['candidate_cover']) < .85
                or quality['center_m'] > min(12, max(2, .25 * sqrt(plot.area)))
                or sum(part.area for part in shapes) > 1.05 * merged.area):
            return dict(detail, reason='union_disagreement')
        if any(self.targets.geometries[j].intersection(part).area > .20 * part.area
               for part in shapes for j in self.targets.query(part, predicate='intersects')
               if j != index):
            return dict(detail, reason='shared_source_part')
        heights = [self.features[i].height_m for i in inside]
        detail['heights_m'] = heights
        if any(height is None for height in heights):
            return dict(detail, reason='missing_part_height')
        middle = median(heights)
        if max(heights) - min(heights) > max(2, .10 * middle):
            return dict(detail, reason='mixed_part_heights')
        return dict(detail, reason='accepted', height_m=round(middle, 2))


def review_groups(buildings, report, features, source):
    checked = list(checked_plots(buildings, report))
    shapes = [footprint(plot)[0] for plot, _ in checked]
    groups = Groups(features, shapes)
    evidence, audit, controls = {}, {}, []
    for index, (_, prior) in enumerate(checked):
        eligible = prior['method'] == 'footprint_width'
        if not eligible and not held_out(prior):
            continue
        detail = groups.match(index, shapes[index])
        accepted = detail['reason'] == 'accepted'
        key = prior['id']
        if eligible:
            audit[key] = detail
            if accepted and round(detail['height_m']) != prior['height_m']:
                components = '+'.join(detail['components'])
                evidence[key] = dict(footprint_sha256=prior['footprint_sha256'], kind='estimate',
                                     height_m=detail['height_m'], reference=f'{source}/{components}')
            elif accepted:
                detail['reason'] = 'same_rendered_height'
        elif accepted:
            controls.append((detail['height_m'] - prior['height_m'],
                             prior['baseline_m'] - prior['height_m']))
    return evidence, dict(plots=audit, control=compare(controls))
