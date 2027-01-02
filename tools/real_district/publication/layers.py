"""将实际参与生成的地物与高程分层保存，离线重建无需上游图块。"""
import json

import numpy as np

from ..build.world import scratch_path
from ..production.storage import read, write
from ..regions.heights import resolve
from ..regions.vectors import extract


def freeze(data, cache, output, scratch):
    spec = read(data/'inputs.json')
    token = scratch_path.set(scratch)
    try:
        vectors, heights = extract(cache, spec['center'], spec, height_context=True)
        try:
            np.save(output/'terrain.npy', heights, allow_pickle=False)
        finally:
            if isinstance(heights, np.memmap):
                heights._mmap.close()
    finally:
        scratch_path.reset(token)
    plots, report = resolve(vectors['buildings'], spec, context=vectors.pop('height_context'))
    if report != read(data/'height-report.json'):
        raise ValueError('提取的高度报告与制作版不符，请用原版本重试')
    vectors['buildings'] = plots
    with (output/'features.json').open('x', encoding='utf-8') as stream:
        json.dump(vectors, stream, ensure_ascii=False, separators=(',', ':'), allow_nan=False)
    base = read(data/'base-info.json')
    patch = read(data/'patch.json')
    result = read(data/'result.json')
    if patch['base_version'] != base['version'] or result['version'] != base['version']:
        raise ValueError('精修层与自动底图不符')
    write(output/'inputs.json', spec)
    write(output/'patch.json', patch)
    generation = dict(schema=1, base=base['version'], start=base['spawn'], spawn=result['spawn'],
                      entries=result['entries'], layered=(data/'world'/'city.horizon').is_file())
    if 'name' not in spec:
        generation['name'] = result['name']
    write(output/'generation.json', generation)
