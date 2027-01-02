"""只从公开数据重新生成世界，不读取玩家存档、不访问网络。"""
from argparse import ArgumentParser
from contextlib import ExitStack
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np

from .. import edits
from ..build import native
from ..build.world import PALETTE, scratch_path
from ..production.budget import check_resources, workers
from ..production.profile import generate
from ..production.storage import digest, publish, read
from ..regions.extent import LEGACY, city_scale, field, validate


def rebuild(source, bridge, output):
    spec = read(source/'inputs.json')
    recipe = read(source/'generation.json')
    if recipe['schema'] != 1:
        raise ValueError('不支持的地图重建清单')
    if 'format' in recipe:
        from .columns import rebuild_columns
        return rebuild_columns(source, bridge, output, spec, recipe)
    extent = validate(spec.get('extent_m', LEGACY))
    with publish(output) as folder, ExitStack() as resources:
        folder.mkdir()
        check_resources(folder, extent)
        scratch = Path(resources.enter_context(TemporaryDirectory(dir=folder.parent)))
        token = scratch_path.set(scratch)
        resources.callback(scratch_path.reset, token)
        terrain = np.load(source/'terrain.npy', allow_pickle=False, mmap_mode='r')
        resources.callback(terrain._mmap.close)
        if terrain.shape != field(extent)[::-1] or terrain.dtype.kind != 'f':
            raise ValueError('高程网格与选区不符')
        data = read(source/'features.json')
        if data.get('extent_m') != spec.get('extent_m'):
            raise ValueError('地物与选区不符')
        blocks = scratch/'blocks' if city_scale(extent) else None
        world, doors, _ = generate(data, terrain, spec, blocks=blocks, workers=workers(extent))
        resources.callback(world.close)
        before = world.hashes()
        world.version = digest([spec, PALETTE, before])
        if world.version != recipe['base'] or len(doors) != recipe['entries']:
            raise ValueError('自动底图或入口不一致，请核对重建版本和依赖')
        layered = recipe['layered']
        name = spec['name'] if 'name' in spec else recipe['name']
        native.save(bridge, folder/'base', world, recipe['start'], before, name=name, city=layered)
        if not edits.apply(world, read(source/'patch.json')):
            raise ValueError('精修为空')
        changed = sorted(k for k, value in world.hashes().items() if before[k] != value)
        native.save(bridge, folder/'world', world, recipe['spawn'], changed, 'base', name, city=layered)
        (folder/'world'/'SOURCE.txt').write_bytes((source/'SOURCE.txt').read_bytes())
    return output/'world'


if __name__ == '__main__':
    parser = ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path, help='解压得到的 rebuild 目录')
    parser.add_argument('bridge', type=Path, help='本地构建的原生建档工具')
    parser.add_argument('output', type=Path, help='不存在的新输出目录')
    args = parser.parse_args()
    print(rebuild(args.source, args.bridge.resolve(), args.output))
