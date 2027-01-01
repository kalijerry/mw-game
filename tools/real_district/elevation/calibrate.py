"""将单个街区里可复核的估高偏差，作为单独的低可信补充资料输出。"""
import argparse
from collections import Counter
from hashlib import sha256
import json
from math import floor, hypot
from pathlib import Path
from statistics import mean, median

from ..regions.height_evidence import correction


def cell(row):
    return tuple(floor(x / 100) for x in row['center'])


def delta(rows, baseline):
    # 只修正一半中位残差，且不超过原估高的一半。
    shift = (median(r['height_m'] for r in rows) - baseline) / 2
    bound = baseline // 2
    return max(-bound, min(bound, round(shift)))


def calibrate(rows, baseline):
    groups = {cell(r) for r in rows}
    fit = dict(samples=len(rows), sectors=len(groups), enabled=False)
    if len(rows) < 12 or len(groups) < 6:
        return dict(fit,reason='insufficient_support')
    folds = {}
    for key in sorted(groups):
        train = [r for r in rows if cell(r) != key]
        if len(train) < 8:
            return dict(fit,reason='clustered_support')
        folds[key] = delta(train,baseline)
    shift = delta(rows,baseline)
    cases = []
    for r in rows:
        actual = r['height_m']
        pred = baseline + folds[cell(r)]
        cases.append(dict(id=r['id'], sector=cell(r), expected_m=actual, predicted_m=pred,
                          prior_error_m=abs(baseline-actual), error_m=abs(pred-actual)))
    before = mean(c['prior_error_m'] for c in cases)
    after = mean(c['error_m'] for c in cases)
    improved = sum(case['error_m'] < case['prior_error_m'] for case in cases)
    # 每次整片留出后修正方向必须一致，不能只因为少量离群值通过。
    accepted = (all(d*shift > 0 for d in folds.values()) and improved >= len(rows)*.6
                and before-after >= 1 and after <= before*.9)
    return dict(fit,enabled=accepted,delta_m=shift,prior_mae_m=round(before,3),
                mae_m=round(after,3),improved=improved,cases=cases,
                reason='accepted' if accepted else 'spatial_validation_failed')


def donors(rows, evidence):
    eligible = []
    for r in rows:
        if (r.get('supplemental_method') != 'documented_height'
                or r['method'] != 'supplemental_override'
                or r.get('restored_context_footprint')):
            continue
        item = correction(evidence[r['id']],r['footprint_sha256'],r['id'])
        if (item != r['evidence'] or item['kind'] != 'documented'
                or item['height_m'] is None or max(3,round(item['height_m'])) != r['height_m']):
            raise ValueError(f"报告与补充资料不符 {r['id']}")
        eligible.append(r)
    counts = Counter(r['evidence']['reference'] for r in eligible)
    return [r for r in eligible if counts[r['evidence']['reference']]==1]


def estimate(report,evidence):
    rows = report['buildings']
    ids = {r['id']:r['footprint_sha256'] for r in rows}
    if len(ids)!=len(rows):
        raise ValueError('请核对重复编号')
    counts = Counter(ids.values())
    for k,item in evidence.items():
        if k not in ids:
            raise ValueError(f'资料与街区报告不一致 {k}')
        correction(item,ids[k],k)
    output = dict(evidence)
    audit = dict(method='spatial_bias_v1',groups={},plots={})
    for base in sorted({r['baseline_m'] for r in rows if r['method']=='footprint_width'}):
        members = [r for r in rows if r['baseline_m']==base]
        samples = donors([r for r in members if counts[r['footprint_sha256']]==1],evidence)
        fit = calibrate(samples,base)
        audit['groups'][str(base)] = fit
        tag = sha256(json.dumps(fit,sort_keys=True).encode()).hexdigest()
        for r in members:
            k = r['id']
            if r['method']!='footprint_width' or k in output:
                continue
            reason = fit['reason']
            if counts[r['footprint_sha256']]!=1:
                reason = 'duplicate_footprint'
            elif r.get('restored_context_footprint') or r.get('context_status')=='incomplete_footprint':
                reason = 'boundary'
            elif fit['enabled']:
                x,z = r['center']
                nearby = [s for s in samples if hypot(x-s['center'][0],z-s['center'][1])<=150]
                if len({cell(s) for s in nearby}) < 2:
                    reason = 'outside_support'
                else:
                    reference = f"spatial_bias_v1/{base}m/{len(samples)}@{tag}"
                    output[k] = dict(kind='estimate',footprint_sha256=r['footprint_sha256'],
                                     height_m=base+fit['delta_m'],reference=reference)
            audit['plots'][k] = reason
    audit['added'] = len(output)-len(evidence)
    return output,audit


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ['report','evidence','output','audit']:
        parser.add_argument('--'+key,type=Path,required=True)
    args = parser.parse_args()
    if args.output.exists() or args.audit.exists() or args.output.resolve()==args.audit.resolve():
        parser.error('请使用两个不同的新文件')
    report = json.loads(args.report.read_text('utf-8'))
    evidence = json.loads(args.evidence.read_text('utf-8'))
    enhanced,audit = estimate(report,evidence)
    for path,content in ((args.audit,audit),(args.output,enhanced)):
        path.parent.mkdir(parents=True,exist_ok=True)
        with path.open('x',encoding='utf-8') as out:
            json.dump(content,out,ensure_ascii=False,indent=2,sort_keys=True)
            out.write('\n')


if __name__ == '__main__':
    main()
