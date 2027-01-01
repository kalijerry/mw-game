"""核对激光雷达估高与地政图层的建筑顶底标高。"""
from shapely import STRtree, union_all

from ..production.storage import file_hash, read
from ..regions.height_evidence import footprint
from . import snapshot
from .providers import features, numeric


def catalogue(path, center):
    pages = snapshot.read(read(path), 'hk', center)
    records = list(features('hk', center, pages))
    levels = {}
    for page in pages:
        for row in page['features']:
            props = row['properties']
            if props['Status'] == 'Active':
                levels[str(props['BuildingCSUID'])] = (
                    numeric(props['BaseHeight']), numeric(props['TopHeight']))
    return records, levels


def shared_podium(plot, rows):
    """同时核对覆盖目标屋面的多塔楼和与它们相连的裙房。"""
    groups = []
    for podium, ground, podium_top, podium_cover in rows:
        if podium_cover < .80:
            continue
        towers = [(tower, top, plot.intersection(tower.geometry))
                  for tower, base, top, cover in rows
                  if cover >= .10 and ground < base and abs(base - podium_top) <= 1
                  and top >= podium_top + 2]
        if len(towers) < 2 or max(top for _, top, _ in towers) - min(top for _, top, _ in towers) > 2:
            continue
        parts = [part for _, _, part in towers]
        combined = union_all(parts)
        if (combined.area < .85 * plot.area or combined.intersection(podium.geometry).area < .85 * combined.area
                or sum(part.area for part in parts) > 1.05 * combined.area):
            continue
        sources = sorted(tower.feature_id for tower, _, _ in towers)
        height = sum((top - ground) * part.area for _, top, part in towers) / combined.area
        groups.append((height, sources + [podium.feature_id]))
    return groups


def supports(plot, records, tree, levels, estimate):
    rows = []
    for index in tree.query(plot, predicate='intersects'):
        feature = records[index]
        bottom, top = levels[feature.feature_id]
        if feature.height_m is None or bottom is None or top is None:
            continue
        area = plot.intersection(feature.geometry).area
        rows.append((feature, bottom, top, area / plot.area))
    rows.sort(key=lambda row: (-row[3], row[0].feature_id))
    detail = dict(reason='cadastre_disagreement',
                  overlapping=[dict(feature=f.feature_id, bottom_m=b, top_m=t, coverage=round(c, 3))
                               for f, b, t, c in rows if c >= .05])
    heights = []
    for roof, base, top, cover in rows:
        if cover < .80:
            continue
        heights.append((top - base, [roof.feature_id]))
        for podium, ground, podium_top, podium_cover in rows:
            common = plot.intersection(roof.geometry).intersection(podium.geometry).area
            if (podium.feature_id != roof.feature_id and ground < base
                    and abs(base - podium_top) <= 1 and podium_cover >= .50
                    and common >= .50 * plot.area):
                heights.append((top - ground, [roof.feature_id, podium.feature_id]))
    heights.extend(shared_podium(plot, rows))
    matching = [(height, keys) for height, keys in heights
                if abs(height - estimate) <= min(4, max(2, .08 * estimate))]
    if len(matching) == 1:
        height, keys = matching[0]
        detail.update(reason='accepted', height_m=round(height, 2), features=keys)
    return detail


def corroborate(path, center, buildings, candidates, audit):
    records, levels = catalogue(path, center)
    tree = STRtree([feature.geometry for feature in records])
    digest = file_hash(path)
    for plot in buildings:
        key = plot['id']
        if key not in candidates:
            continue
        candidate = candidates[key]
        geometry, _ = footprint(plot)
        check = supports(geometry, records, tree, levels, candidate['height_m'])
        detail = audit['plots'][key]
        detail['cadastre'] = check
        detail['reason'] = check['reason']
        if check['reason'] != 'accepted':
            del candidates[key]
            continue
        branch = '+'.join(check['features'])
        candidate['reference'] += f'+hk_cadastre@{digest}/{branch}'
    audit['cadastre_sha256'] = digest
