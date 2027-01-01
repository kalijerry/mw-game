"""只输出旧宽度回退轮廓的校正，另记匹配质量和可比较样本。"""
from collections import Counter
from statistics import mean

from ..regions.height_evidence import footprint
from .geometry import FootprintIndex


def compare(rows):
    if not rows:
        return dict(samples=0, mae_m=None, bias_m=None, baseline_mae_m=None)
    return dict(samples=len(rows), mae_m=round(mean(abs(r[0]) for r in rows), 3),
                bias_m=round(mean(r[0] for r in rows), 3),
                baseline_mae_m=round(mean(abs(r[1]) for r in rows), 3))


def checked_plots(buildings, old_report):
    old = {row['id']: row for row in old_report['buildings']}
    ids = {plot['id'] for plot in buildings}
    if ids != old.keys() or len(ids) != len(old_report['buildings']) or len(ids) != len(buildings):
        raise ValueError('历史审计与提取轮廓编号不一致')
    for plot in buildings:
        _, digest = footprint(plot)
        row = old[plot['id']]
        if digest != row['footprint_sha256']:
            raise ValueError(f"历史审计的轮廓摘要已变化 {plot['id']}")
        yield plot, row


def held_out(row):
    return row['method'] == 'render_height' and int(row['footprint_sha256'], 16) % 5 == 0


def review(buildings, old_report, features, source):
    indexed = FootprintIndex(features)
    matches, owners = [], Counter()
    for plot, prior in checked_plots(buildings, old_report):
        geometry, _ = footprint(plot)
        match, detail = indexed.match(geometry)
        matches.append((prior, match, detail))
        if match is not None:
            owners[match.feature_id] += 1
    output, audit, control = {}, {}, []
    for prior, match, detail in matches:
        key = prior['id']
        reason = problem(match, owners, detail)
        if prior['method'] == 'footprint_width':
            audit[key] = dict(detail, reason=reason, prior_m=prior['height_m'])
            if reason == 'accepted':
                row = dict(footprint_sha256=prior['footprint_sha256'], kind='documented',
                           reference=f'{source}/{match.feature_id}')
                if match.height_m is not None:
                    row['height_m'] = match.height_m
                if match.floors is not None:
                    row['floors'] = match.floors
                output[key] = row
                audit[key].update(row, confidence='medium')
        elif held_out(prior) and reason == 'accepted' and match.height_m is not None:
            control.append((match.height_m - prior['height_m'], prior['baseline_m'] - prior['height_m']))
    return output, dict(candidates=len(features),
                        reasons=dict(Counter(row['reason'] for row in audit.values())),
                        control_reference='render_height', control=compare(control), plots=audit)


def problem(match, owners, detail):
    if match is None:
        return detail['reason']
    if owners[match.feature_id] != 1:
        return 'shared_source_footprint'
    if match.height_m is None and match.floors is None:
        return 'no_valid_height'
    return 'accepted'
