"""把单体使用执照、原始建筑对象和城市白模交叉核对。"""
from collections import defaultdict
import re
from unicodedata import normalize
from xml.etree.ElementTree import iterparse

from shapely import STRtree, union_all

from ..regions.height_evidence import footprint, metres
from .building_records import raw_geometry
from .geometry import FootprintIndex
from .providers import Feature
from .review import checked_plots
from .taipei import features, verify_cache


DISTRICTS = {'tw': '萬華區', 'tw_dihua': '大同區'}


def address(value):
    text = re.sub(r'\s+', '', normalize('NFKC', value)).removeprefix('臺北市').removeprefix('台北市')
    match = re.match(r'(?:萬華區|大同區)[^號]+\d+號(?:之\d+)?', text)
    return match[0] if match else None


def quantity(text, unit):
    found = re.fullmatch(r'\s*(\d+(?:\.\d+)?)\s*' + unit + r'\s*', text or '')
    return float(found[1]) if found else 0


def permits(path):
    index = defaultdict(list)
    for _, node in iterparse(path, events=('end',)):
        if node.tag != 'Data':
            continue
        entries = node.findall('建築地點/地址')
        addresses = {value for entry in entries if (value := address(entry.text or ''))}
        if addresses:
            item = dict(permit=node.findtext('執照號碼'), original=node.findtext('原核發執照'),
                        status=node.findtext('建造類別'), issued=node.findtext('發照日期'),
                        buildings=node.findtext('建物資訊/棟數'), floors=node.findtext('建物資訊/地上層數'),
                        height_m=quantity(node.findtext('建物高度'), 'M'),
                        area_m2=quantity(node.findtext('建物面積/建築面積'), '㎡'))
            for value in addresses:
                index[value].append(item)
        node.clear()
    return index


def qualified(record, area):
    return (record['status'] == '新建' and record['buildings'] == '1'
            and re.fullmatch(r'\d{2,3}建字第\d+號', record['original'] or '')
            and re.fullmatch(r'\d{2,3}使字第\d+號', record['permit'] or '')
            and re.fullmatch(r'[1-9]\d?', record['floors'] or '') and int(record['floors']) <= 79
            and metres(record['height_m']) and .80 * area <= record['area_m2'] <= 1.20 * area)


def find_addresses(outline, nodes, node_index, original, district):
    options = [(nodes[i][0], nodes[i][2]) for i in node_index.query(outline, predicate='contains')]
    options.append(original)
    result = defaultdict(set)
    for key, tags in options:
        for number in tags.get('addr:housenumber', '').split(';'):
            road = tags.get('addr:street')
            if number and road:
                value = address(district + road + number.removesuffix('號') + '號')
                if value:
                    result[value].add(key)
    return result


def model_roof(plot, features, tree, record):
    height = record['height_m']
    tolerance = min(3, max(1.5, .06 * height))
    roofs = []
    for index in tree.query(plot, predicate='intersects'):
        part = features[index]
        intersection = plot.intersection(part.geometry)
        if (part.height_m is not None and abs(part.height_m - height) <= tolerance
                and intersection.area >= .02 * plot.area):
            roofs.append((part, intersection))
    coverage = union_all([intersection for _, intersection in roofs]).area / plot.area
    return dict(coverage=round(coverage, 4), qualified=coverage >= .55,
                parts=[dict(id=part.feature_id, height_m=part.height_m,
                            coverage=round(intersection.area / plot.area, 4)) for part, intersection in roofs])


def review_permits(cache, taipei, locked, slug, center, buildings, report):
    records = permits(cache / 'occupancy.xml')
    model_sha = verify_cache(taipei)
    model = list(features(taipei, center))
    model_index = STRtree([part.geometry for part in model])
    geometry_rows = list(raw_geometry(cache, center))
    nodes = [row for row in geometry_rows if row[1].geom_type == 'Point']
    node_index = STRtree([row[1] for row in nodes])
    shapes = {key: (shape, tags) for key, shape, tags in geometry_rows if shape.area >= 8}
    index = FootprintIndex([Feature(key, shape) for key, (shape, _) in shapes.items()])
    matched = []
    for building, row in checked_plots(buildings, report):
        plot, digest = footprint(building)
        feature, detail = index.match(plot)
        matched.append((row, plot, digest, feature, detail))
    owners = defaultdict(int)
    for _, _, _, feature, _ in matched:
        if feature:
            owners[feature.feature_id] += 1
    actual, audit = {}, {}
    for row, plot, digest, feature, detail in matched:
        if row['method'] != 'footprint_width':
            continue
        key = row['id']
        audit[key] = detail
        if feature is None:
            continue
        if owners[feature.feature_id] != 1:
            detail['reason'] = 'shared_address_footprint'
            continue
        shape, tags = shapes[feature.feature_id]
        addresses = find_addresses(shape, nodes, node_index, (feature.feature_id, tags), DISTRICTS[slug])
        options = {record['permit']: record for value in addresses for record in records.get(value, ())}
        detail['permits'] = [options[k] for k in sorted(options)]
        accepted = [record for record in options.values() if qualified(record, plot.area)]
        if len(accepted) != 1:
            detail['reason'] = 'permit_scope_disagreement' if options else 'no_current_address_record'
            continue
        record, = accepted
        roof = model_roof(plot, model, model_index, record)
        detail['current_roof'] = roof
        if not roof['qualified']:
            detail['reason'] = 'occupancy_height_not_confirmed'
            continue
        if max(3, round(record['height_m'])) == row['height_m']:
            detail['reason'] = 'same_rendered_height'
            continue
        detail.update(reason='accepted', address_objects=sorted({k for values in addresses.values() for k in values}))
        source = locked['files']['occupancy.xml']['sha256']
        raw = locked['files']['buildings.json']['sha256']
        ref = (f"tw_occupancy@{source}/{record['permit']}+osm_footprint@{raw}/{feature.feature_id}"
               f"+tw_city_model_2025@{model_sha}/" + '+'.join(part['id'] for part in roof['parts']))
        actual[key] = dict(footprint_sha256=digest, kind='estimate', height_m=record['height_m'],
                           floors=int(record['floors']), reference=ref)
    return actual, dict(plots=audit, model_sha256=model_sha)
