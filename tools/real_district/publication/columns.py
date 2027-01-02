"""首批城市模型采用已经格化的底图。只还原已登记的公开版列格式。"""
from .. import edits
from ..build import cache, native
from ..build.__main__ import SPAWN, changed
from ..build.world import HEIGHT, PALETTE, World
from ..production.storage import digest, publish, read
from ..source import RELEASE

FORMAT = 'district-columns-v1'


def validate(spec, recipe):
    source = spec['source']
    if (recipe['format'] != FORMAT or recipe['schema'] != 1 or recipe['spawn'] != SPAWN
            or spec['generator'] != 'district-v1' or spec['height'] != HEIGHT
            or spec['palette'] != dict(list(PALETTE.items())[:25])
            or any(source[k] != RELEASE[k] for k in ('sha256', 'version', 'bytes'))
            or digest([spec, recipe['columns']]) != recipe['base']):
        raise ValueError('格化底图版本、来源或摘要不符')
    changed({}, recipe['columns'])
    changed({}, recipe['final_columns'])


def load(path, recipe):
    # 先限制成员和体积，再逐列核对摘要。旧版只登记前 25 种材料。
    world = World(recipe['base'])
    try:
        cache.restore(path, world, recipe['columns'])
        if any(max(data) >= 25 for data in world.tiles.values()):
            raise ValueError('底图含未登记的材料')
        return world
    except BaseException:
        world.close()
        raise


def rebuild_columns(source, bridge, output, spec, recipe):
    validate(spec, recipe)
    with publish(output) as folder:
        folder.mkdir()
        world = load(source/'columns.zip', recipe)
        try:
            before = recipe['columns']
            native.save(bridge, folder/'base', world, SPAWN, before)
            if not edits.apply(world, read(source/'patch.json')) or world.hashes() != recipe['final_columns']:
                raise ValueError('精修结果与复核记录不符')
            dirty = changed(before, recipe['final_columns'])
            native.save(bridge, folder/'world', world, SPAWN, dirty, 'base')
            (folder/'world'/'SOURCE.txt').write_bytes((source/'SOURCE.txt').read_bytes())
        finally:
            world.close()
    return output/'world'
