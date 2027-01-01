"""核对连片楼体的主要屋面，并比较两套表达的一致性。"""
from statistics import median

from shapely import STRtree, union_all

from ..regions.height_evidence import footprint
from .review import checked_plots, compare, held_out


class Roofs:
    def __init__(self, features):
        self.features = features
        self.tree = STRtree([f.geometry for f in features])

    def support(self, plot):
        rows = []
        for index in self.tree.query(plot, predicate='intersects'):
            feature = self.features[index]
            overlap = plot.intersection(feature.geometry)
            if overlap.area < max(2, plot.area * .025):
                continue
            rows.append((overlap, feature.height_m, feature.feature_id))
        covered = union_all([part for part, _, _ in rows]).area
        if covered < .85 * plot.area or sum(part.area for part, _, _ in rows) > 1.04 * covered:
            return dict(reason='roof_partition_disagreement')
        for _, height, _ in sorted(rows, key=lambda row: (-row[0].area, row[2])):
            if height is None:
                continue
            band = [(part.area, h, key) for part, h, key in rows
                    if h is not None and abs(h - height) <= max(2, .12 * height)]
            area = sum(size for size, _, _ in band)
            if area < .80 * plot.area:
                continue
            estimate = sum(size * h for size, h, _ in band) / area
            return dict(reason='accepted', coverage=round(area / plot.area, 3),
                        height_m=round(estimate, 2), features=sorted(key for _, _, key in band))
        return dict(reason='no_dominant_roof_height')


def agreement(plot, catalog, model):
    record, mesh = catalog.support(plot), model.support(plot)
    detail = dict(catalog=record, mesh=mesh)
    if record['reason'] != 'accepted' or mesh['reason'] != 'accepted':
        return dict(detail, reason='roof_partition_unconfirmed')
    heights = [record['height_m'], mesh['height_m']]
    height = median(heights)
    if abs(heights[0] - heights[1]) > max(2, .12 * height):
        return dict(detail, reason='roof_height_disagreement')
    return dict(detail, reason='accepted', height_m=round(height, 1))


def review_roofs(buildings, report, catalog, mesh, source):
    audit, controls, evidence = {}, [], {}
    left, right = Roofs(catalog), Roofs(mesh)
    for building, row in checked_plots(buildings, report):
        eligible = row['method'] == 'footprint_width'
        if not eligible and not held_out(row):
            continue
        plot, digest = footprint(building)
        detail = agreement(plot, left, right)
        key = row['id']
        accepted = detail['reason'] == 'accepted'
        if eligible:
            audit[key] = detail
            if accepted and abs(round(detail['height_m']) - row['height_m']) >= 2:
                feature_ids = '+'.join(detail['catalog']['features'] + detail['mesh']['features'])
                evidence[key] = dict(footprint_sha256=digest, kind='estimate',
                                     height_m=detail['height_m'], reference=f'{source}/{feature_ids}')
            elif accepted:
                detail['reason'] = 'change_within_rounding_threshold'
        elif accepted:
            controls.append((detail['height_m'] - row['height_m'],
                             row['baseline_m'] - row['height_m']))
    control = compare(controls)
    qualified = control['samples'] >= 8 and control['mae_m'] <= .8 * control['baseline_mae_m']
    if not qualified:
        for key in evidence:
            audit[key]['reason'] = 'roof_agreement_control_not_qualified'
        evidence.clear()
    return evidence, dict(plots=audit, control=control)
