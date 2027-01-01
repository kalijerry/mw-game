"""以街区瓦片相同的局部坐标系统核对独立测绘轮廓。"""
from math import cos, radians, sqrt

import mercantile
import numpy as np
from shapely import STRtree, transform
from shapely.geometry import box


WINDOW = box(-250, -250, 250, 250)
MIN_IOU = .68
MIN_COVER = .72


def local(geometry, center):
    lat, lon = center
    cx, cy = mercantile.xy(lon, lat)
    scale = cos(radians(lat))

    def project(coords):
        xy = np.asarray([mercantile.xy(x, y) for x, y in coords]).reshape(-1, 2)
        return (xy - (cx, cy)) * (scale, -scale)

    return transform(geometry, project)


def bounds(center, padding=60):
    lat, lon = center
    x, y = mercantile.xy(lon, lat)
    radius = (250 + padding) / cos(radians(lat))
    west, south = mercantile.lnglat(x - radius, y - radius)
    east, north = mercantile.lnglat(x + radius, y + radius)
    return west, south, east, north


def geographic(geometry, center):
    lat, lon = center
    cx, cy = mercantile.xy(lon, lat)
    scale = cos(radians(lat))

    def project(coords):
        xy = coords / (scale, -scale) + (cx, cy)
        return np.asarray([mercantile.lnglat(x, y) for x, y in xy]).reshape(-1, 2)

    return transform(geometry, project)


def measurements(plot, candidate):
    intersection = plot.intersection(candidate).area
    return dict(iou=intersection / (plot.area + candidate.area - intersection),
                plot_cover=intersection / plot.area,
                candidate_cover=intersection / candidate.area,
                center_m=plot.centroid.distance(candidate.centroid))


class FootprintIndex:
    def __init__(self, features):
        self.features = features
        self.tree = STRtree([f.geometry for f in features])

    def match(self, plot):
        ranked = []
        for i in self.tree.query(plot, predicate='intersects'):
            feature = self.features[i]
            scores = measurements(plot, feature.geometry)
            ranked.append((feature, scores))
        if not ranked:
            return None, {'reason': 'no_overlap'}
        ranked.sort(key=lambda row: (-row[1]['iou'], row[0].feature_id))
        best, scores = ranked[0]
        evidence = {key: round(value, 4) for key, value in scores.items()}
        evidence.update(feature=best.feature_id, candidates=len(ranked))
        if (scores['iou'] < MIN_IOU or scores['plot_cover'] < MIN_COVER
                or scores['candidate_cover'] < MIN_COVER):
            return None, dict(evidence, reason='shape_disagreement')
        if scores['center_m'] > min(12, max(2, .25 * sqrt(plot.area))):
            return None, dict(evidence, reason='center_disagreement')
        if any(other['iou'] >= scores['iou'] - .15 for _, other in ranked[1:]):
            return None, dict(evidence, reason='ambiguous')
        return best, evidence
