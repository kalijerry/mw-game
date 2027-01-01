"""核对设计方公开记录的建筑编号和米制高度。"""
from math import isfinite

from ..production.storage import read
from ..regions.height_evidence import metres
from .building_records import DESIGN, raw_geometry
from .providers import Feature
from .review import review


def review_design(cache, lock, center, buildings, report):
    rows = read(cache / 'design-values.json')
    if (rows.get('source') != DESIGN or not rows.get('published') or not isinstance(rows.get('facts'), dict)):
        raise ValueError('设计记录来源或发布时间不符')
    facts = rows['facts']
    candidates = []
    for key, geometry, tags in raw_geometry(cache, center):
        fact = facts.get(key)
        if fact is None or geometry.area < 8:
            continue
        label = fact['label']
        target_area = fact['area_m2']
        if (type(target_area) not in (int, float) or not isfinite(target_area) or target_area <= 0
                or not metres(fact['height_m']) or not isinstance(label, str) or not label.strip()):
            raise ValueError(f'设计记录尺寸不符 {key}')
        if (tags.get('name', '').removesuffix('栋') == label
                and .75 * target_area <= geometry.area <= 1.25 * target_area):
            candidates.append(Feature(key, geometry, fact['height_m']))
    source = lock['files']['design-values.json']['sha256']
    raw = lock['files']['buildings.json']['sha256']
    added, detail = review(buildings, report, candidates, f'cn_design_notes@{source}')
    for key, row in list(added.items()):
        attempt = detail['plots'][key]
        attempt['design'] = facts[attempt['feature']]
        if max(3, round(row['height_m'])) == attempt['prior_m']:
            attempt['reason'] = 'same_rendered_height'
            del added[key]
        else:
            row.update(kind='estimate', reference=f"{row['reference']}+osm_footprint@{raw}/{attempt['feature']}")
            attempt.update(row, confidence='low')
    return added, detail
