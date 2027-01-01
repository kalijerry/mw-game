"""核对两轮实生成的入口，拒绝使原有入口消失的新增估高。"""
from argparse import ArgumentParser
from pathlib import Path

from ..build.entrance_records import iter_entrances
from ..production.storage import code, file_hash, publish, read, write


def indexed(rows, key):
    values = {row[key]: row for row in rows}
    if len(values) != len(rows):
        raise ValueError(f'重复的 {key}')
    return values


def inventory(site):
    root = Path(site['data'])
    plots = indexed(read(root / 'height-report.json')['buildings'], 'id')
    doors = set()
    for door in iter_entrances(root):
        key = door['id']
        if key in doors:
            raise ValueError('重复的 id')
        doors.add(key)
    if not doors <= plots.keys():
        raise ValueError('入口缺少对应建筑')
    return plots, doors


def screen(previous, candidate, audit, evidence):
    before, prior_doors = inventory(previous)
    after, current_doors = inventory(candidate)
    if before.keys() != after.keys():
        raise ValueError('两轮建筑清单不同')
    rejected = {}
    for key, old in before.items():
        new = after[key]
        fingerprint = old['footprint_sha256']
        if not fingerprint or fingerprint != new['footprint_sha256']:
            raise ValueError(f'轮廓发生变化 {key}')
        lost = key in prior_doors and key not in current_doors
        row = audit['plots'].get(key)
        correction = row and row['correction']
        if not correction:
            if lost or old['height_m'] != new['height_m']:
                raise ValueError(f'未改高的建筑发生变化 {key}')
            continue
        if (old['method'] != 'footprint_width' or new['method'] != 'supplemental_override'
                or evidence.get(key) != correction or correction['footprint_sha256'] != fingerprint
                or row['height_m'] != old['height_m'] or row['new_height_m'] != new['height_m']
                or any(new['evidence'].get(field) != correction.get(field)
                       for field in ('reference', 'kind', 'height_m', 'floors'))):
            raise ValueError(f'估高依据与实际生成不符 {key}')
        if lost:
            rejected[key] = dict(reason='lost_entrance', prior_m=old['height_m'],
                                 replay_m=new['height_m'], correction=correction)
    if not audit['plots'].keys() <= before.keys():
        raise ValueError('候选清单含未知建筑')
    return rejected


def guard(baseline, replay, source, output):
    audit = read(source / 'recheck.json')
    if file_hash(baseline) != audit['baseline_sha256']:
        raise ValueError('基准清单与复核记录不匹配')
    previous = indexed(read(baseline)['sites'], 'slug')
    candidate = indexed(read(replay)['sites'], 'slug')
    if not previous or previous.keys() != candidate.keys() or previous.keys() != audit['sites'].keys():
        raise ValueError('两轮街区清单不一致')
    rejected = {}
    with publish(output) as dest:
        (dest / 'evidence').mkdir(parents=True)
        for slug, site in previous.items():
            name = code(slug) + '.json'
            evidence = read(source / 'evidence' / name)
            losses = screen(site, candidate[slug], audit['sites'][slug], evidence)
            if losses:
                rejected[slug] = losses
            write(dest / 'evidence' / name, {k: v for k, v in evidence.items() if k not in losses})
        write(dest / 'rejections.json', rejected)
    return rejected


def main():
    parser = ArgumentParser(description=__doc__)
    for flag in ('baseline', 'replay', 'source', 'output'):
        parser.add_argument(f'--{flag}', type=Path, required=True)
    rejected = guard(**vars(parser.parse_args()))
    print(f'保留旧估高 {sum(map(len, rejected.values()))} 栋，请重新生成受影响的街区并验收入口。')


if __name__ == '__main__':
    main()
