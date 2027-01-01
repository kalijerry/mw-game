"""按逐栋轮廓与不同航测时相核对英国的稳定屋面。"""
from collections import defaultdict

from rasterio.warp import transform_geom
from shapely.geometry import Polygon, mapping, shape

from ..production.storage import file_hash, read
from ..regions.height_evidence import footprint
from .gb_lidar import CRS, mosaics, snapshot
from .geometry import geographic, local, measurements
from .review import checked_plots, compare, held_out
from .roof_core import estimate_core


CURRENT_FLIGHT = '20201212_20201212'
REVIEWED = {
    'gb_towerbridge': (
        (24838681, 'Ginger Apartments', 'Cayenne Court', '1',
         'https://moderngov.southwark.gov.uk/documents/g3758/Public%20reports%20pack%20Tuesday%2008-Mar-2011%2019.00%20Planning%20Committee%20decommissioned%20for%20planning%20com.pdf?T=10#page=96'),
    ),
}
ALTERED = {
    ('gb_towerbridge', 'plot-00096'): 'https://dmitrodevelopment.co.uk/projects/restaurant-story-london-bridge/',
}


def identity(cache, record, center, plots):
    way_id, name, street, number, corroborating_url = record
    source = cache / f'way-{way_id}.json'
    elements = read(source)['elements']
    ways = [row for row in elements if row['type'] == 'way']
    if len(ways) != 1 or ways[0]['id'] != way_id:
        raise ValueError(f'建筑对象快照与复核编号不符 {source.name}')
    way, = ways
    tags = way['tags']
    if ((tags.get('name'), tags.get('addr:street'), tags.get('addr:housenumber'))
            != (name, street, number) or tags.get('building') != 'apartments'):
        raise ValueError(f'建筑身份已改变 {source.name}')
    nodes = {row['id']: (row['lon'], row['lat']) for row in elements if row['type'] == 'node'}
    ring = [nodes[node] for node in way['nodes']]
    if len(ring) < 4 or ring[0] != ring[-1]:
        raise ValueError(f'建筑对象轮廓未闭合 {source.name}')
    surface = local(Polygon(ring), center)
    if not surface.is_valid or surface.area <= 0:
        raise ValueError(f'建筑对象轮廓无效 {source.name}')
    matches = [(key, measurements(plot, surface)) for key, plot in plots.items()
               if plot.intersects(surface)]
    ordered = sorted(matches, key=lambda pair: (-pair[1]['iou'], pair[0]))
    if not ordered:
        return {}
    (key, detail), *others = ordered
    if (min(detail['iou'], detail['plot_cover'], detail['candidate_cover']) < .90
            or detail['center_m'] > 3
            or any(scores['candidate_cover'] >= .10 for _, scores in others)):
        return {}
    return {key: dict(**{field: round(value, 4) for field, value in detail.items()},
                      object_id=f'way/{way_id}', version=way['version'],
                      osm_sha256=file_hash(source), existing_address_source=corroborating_url)}


def control_qualified(detail):
    return detail['samples'] >= 8 and detail['mae_m'] <= .8 * detail['baseline_mae_m']


def support(attempts, controls):
    current = attempts.get(CURRENT_FLIGHT, {})
    if current.get('reason') != 'accepted':
        return 'current_roof_not_confirmed', []
    dated = [date for date, sample in attempts.items() if date != CURRENT_FLIGHT
             and sample['reason'] == 'accepted' and control_qualified(controls[date])]
    if not dated:
        return 'archive_control_or_coverage_not_qualified', []
    heights = [sample['height_m'] for sample in attempts.values() if sample['reason'] == 'accepted']
    limit = min(1.5, max(.5, .05 * current['height_m']))
    if max(heights) - min(heights) > limit:
        return 'height_changed_between_flights', dated
    return 'accepted', dated


def review(cache, slug, center, buildings, report):
    manifest, digest = snapshot(cache, slug)
    footprints, samples, sources = {}, {}, {}
    attempts_by_plot = defaultdict(dict)
    controls_by_date = defaultdict(list)
    for building, row in checked_plots(buildings, report):
        plot, _ = footprint(building)
        footprints[row['id']] = plot
        if (row['method'] != 'footprint_width' and not held_out(row)) or any(
                abs(p) >= 249.999 for p in plot.bounds):
            continue
        project = shape(transform_geom('EPSG:4326', CRS, mapping(geographic(plot, center))))
        samples[row['id']] = (row, project)
    for date, members, values, affine in mosaics(cache, slug, manifest, center):
        sources[date] = members
        for key, (row, project) in samples.items():
            detail = estimate_core(project, values, affine)
            if row['method'] == 'footprint_width':
                attempts_by_plot[key][date] = detail
            elif detail['reason'] == 'accepted':
                controls_by_date[date].append((detail['height_m'] - row['height_m'],
                                               row['baseline_m'] - row['height_m']))
    controls = {date: compare(controls_by_date.get(date, ())) for date in sources}
    verified = {}
    for entry in REVIEWED.get(slug, ()):
        for key, value in identity(cache, entry, center, footprints).items():
            if key in verified:
                raise ValueError(f'建筑身份有歧义 {key}')
            verified[key] = value
    added, decisions = {}, {}
    for row in report['buildings']:
        if row['method'] != 'footprint_width':
            continue
        key = row['id']
        if key not in samples:
            decisions[key] = dict(reason='roof_near_selection_edge')
            continue
        attempts = attempts_by_plot.get(key, {})
        reason, dated = support(attempts, controls)
        check = dict(reason=reason, surveys=attempts, corroborating_flights=dated)
        decisions[key] = check
        if refuted := ALTERED.get((slug, key)):
            check.update(reason='known_rebuild_after_survey', later_work_source=refuted)
            continue
        if reason != 'accepted':
            continue
        verified_row = verified.get(key)
        if not verified_row:
            check['reason'] = 'building_identity_or_current_scope_not_verified'
            continue
        check['matched_building'] = verified_row
        current = attempts[CURRENT_FLIGHT]['height_m']
        if max(3, round(current)) == row['height_m']:
            check['reason'] = 'same_rendered_height'
            continue
        reference = (f'gb_ea_multitemporal@{digest}/' + '+'.join((*dated, CURRENT_FLIGHT))
                     + f"+osm_footprint@{verified_row['osm_sha256']}/{verified_row['object_id']}")
        added[key] = dict(footprint_sha256=row['footprint_sha256'], kind='estimate',
                          height_m=current, reference=reference)
    return added, dict(plots=decisions, sources=sources, controls=controls, snapshot_sha256=digest)
