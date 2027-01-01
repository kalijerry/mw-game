"""只读核验制作工具输出的原生主维度存档。"""
from hashlib import sha256
import re

from .bundle import ordinary_file
from .checksum import native_checksum
from .city import BASE, HORIZON, REGION_NAME, check_city

_MANIFEST = re.compile(r'save\.([1-9][0-9]*)\.manifest')
_META = re.compile(r'world\.([1-9][0-9]*)\.txt')
_REGION = re.compile(r'r\.(-?[0-9]+)\.(-?[0-9]+)\.(-?[0-9]+)\.([1-9][0-9]*)\.(mwr|mwd)')
_DOMAIN = re.compile(r'state\.([a-z0-9_-]+)\.([1-9][0-9]*)\.mws')
_SIDECARS = {'SOURCE.txt', 'world.txt', 'cheats.txt'}


def _integer(token, *, signed=False):
    if not re.fullmatch(r'-?[0-9]+' if signed else '[0-9]+', token):
        raise ValueError('原生存档整数无效')
    value = int(token)
    if not ((-(1 << 63) <= value < 1 << 63) if signed else (0 <= value < 1 << 64)):
        raise ValueError('原生存档整数越界')
    return value


def _line(lines, prefix):
    text = next(lines, '')
    if not text.startswith(prefix + ' '):
        raise ValueError(f'原生存档缺少 {prefix} 记录')
    return text[len(prefix) + 1:]


def _read(root, files, name, *, limit=None):
    path = root / name
    if name not in files:
        raise ValueError(f'原生存档缺少 {name}')
    ordinary_file(path)
    with path.open('rb') as stream:
        data = stream.read() if limit is None else stream.read(limit + 1)
    if limit is not None and len(data) > limit:
        raise ValueError(f'原生文件超出格式长度 {name}')
    if sha256(data).hexdigest() != files[name]:
        raise ValueError(f'原生文件与封存不符 {path}')
    return data


def _metadata(data, info):
    lines = iter(data.decode('utf-8').splitlines())
    header = next(lines, '')
    if header not in ('mw-world-save 4', 'mw-world-save 5'):
        raise ValueError('原生世界元数据版本不符')
    city = header == 'mw-world-save 5'
    _integer(_line(lines, 'seed'), signed=True)
    spawn = [_integer(coord, signed=True) for coord in _line(lines, 'spawn').split(' ')]
    if len(spawn) != 3 or spawn != info['spawn']:
        raise ValueError('原生世界出生点与读回记录不符')
    records = {}
    for line in lines:
        if line.startswith('names '):
            names = list(lines)
            if (not names or len(names) != _integer(line[6:]) or not all(names)):
                raise ValueError('原生方块名称表不完整')
            break
        found = re.fullmatch(r'record ((?:\\.|[^ \\])+) (.*)', line)
        if found is None:
            raise ValueError('原生世界元数据记录无效')
        key, value = found.groups()
        if key in records:
            raise ValueError('原生世界元数据记录重复')
        records[key] = re.sub(r'\\(.)', lambda m: {'n': '\n', 'r': '\r'}.get(m[1], m[1]), value)
    else:
        raise ValueError('原生方块名称表缺失')
    expected = info.get('expected_bounds',(-250,-250,250,250))
    if records.get('world.bounds','-250,-250,250,250') != ','.join(map(str,expected)):
        raise ValueError('存档的街区边界与选区清单不一致')
    left,top,right,bottom = expected
    if not (left <= spawn[0] < right and top <= spawn[2] < bottom):
        raise ValueError('出生点超出街区边界')
    if (records.get('local_host') != '1' or 'overrides' not in records
            or records.get('district.version') != info['version']
            or records.get('world.name') != info['name']):
        raise ValueError('存档缺少本地宿主标记，或街区身份与交付记录不符')
    if city:
        palette = tuple(records.get('world.city.palette', '').split())
        if (records.get('world.city') != '1' or 'world.bounds' not in records or palette[:len(BASE)] != BASE
                or len(palette) > 128 or not set(palette) <= set(names)):
            raise ValueError('缺少有效的城市配方版本、边界或材质表')
        return expected, palette
    if 'world.city' in records:
        raise ValueError('旧版原生世界不能引用城市配方')
    return None


def _reference(parts, generation):
    if len(parts) < 4:
        raise ValueError('原生存档清单条目字段不足')
    kind, *owner, filename, size, checksum = parts
    if kind in ('region', 'region_delta') and len(owner) == 3:
        coords = tuple(_integer(value, signed=True) for value in owner)
        identity = '.'.join(map(str, coords))
        extension = 'mwr' if kind == 'region' else 'mwd'
        expected = re.fullmatch(rf'r\.{re.escape(identity)}\.([1-9][0-9]*)\.{extension}', filename)
    elif kind == 'meta' and not owner:
        identity = ''
        expected = _META.fullmatch(filename)
    elif kind == 'domain' and len(owner) == 1 and re.fullmatch('[a-z0-9_-]+', owner[0]):
        identity = owner[0]
        expected = re.fullmatch(rf'state\.{re.escape(identity)}\.([1-9][0-9]*)\.mws', filename)
    else:
        raise ValueError('未知原生存档清单条目')
    if expected is None or (file_gen := _integer(expected[1])) > generation:
        raise ValueError(f'原生清单文件名与归属不符 {filename}')
    if not re.fullmatch(r'(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{16})', checksum):
        raise ValueError(f'原生清单的文件校验和格式无效 {filename}')
    return kind, identity, filename, _integer(size), checksum.lower(), file_gen


def check_native(world, files, info):
    manifests = []
    has_city = False
    for filename in files:
        if found := _MANIFEST.fullmatch(filename):
            manifests.append((_integer(found[1]), filename))
        elif filename == HORIZON or REGION_NAME.fullmatch(filename):
            has_city = True
        elif filename not in _SIDECARS and not any(
                pattern.fullmatch(filename) for pattern in (_META, _REGION, _DOMAIN)):
            raise ValueError(f'未知世界文件 {filename}')
    if not manifests or _read(world, files, 'world.txt') != b'mw-world-save 2\nlayout manifest\n':
        raise ValueError('缺少制作工具输出的原生代文件世界')
    if not _read(world, files, 'SOURCE.txt').decode('utf-8').strip():
        raise ValueError('缺少世界数据来源说明')
    generation, name = max(manifests)
    text = _read(world, files, name)
    body, _, tail = text.rpartition(b'checksum ')
    if native_checksum(body, 16).encode() != tail.strip().lower():
        raise ValueError('原生清单校验和不符')
    lines = iter(body.decode('utf-8').splitlines())
    if next(lines, '') != 'mw-save-manifest 4' or _integer(_line(lines, 'gen')) != generation:
        raise ValueError('原生清单版本或代号无效')
    previous = _line(lines, 'prev')
    if previous != 'none' and _integer(previous) >= generation:
        raise ValueError('原生清单上一代编号无效')
    _integer(_line(lines, 'time_ms'))
    if _line(lines, 'algo') != 'fast64':
        raise ValueError('原生清单算法无效')

    entries, deltas, city = {}, {}, None
    for line in lines:
        kind, identity, filename, size, checksum, file_gen = _reference(line.split(' '), generation)
        key = kind, identity
        if kind == 'region_delta':
            if file_gen <= deltas.get(identity, 0):
                raise ValueError('原生区域增量代号没有递增')
            deltas[identity] = file_gen
        elif key in entries:
            raise ValueError('原生清单条目重复')
        else:
            entries[key] = filename
        data = _read(world, files, filename)
        if len(data) != size or native_checksum(data, len(checksum)) != checksum:
            raise ValueError(f'原生文件大小或校验和不符 {filename}')
        if kind == 'meta':
            city = _metadata(data, info)
    regions = {key for kind, key in entries if kind == 'region'}
    if ('meta', '') not in entries or (city is None and not regions) or not deltas.keys() <= regions:
        raise ValueError('原生清单缺少元数据或基础区域')
    if city is not None:
        bounds, palette = city
        check_city(world, files, bounds, palette,
                   lambda name, *, limit: _read(world, files, name, limit=limit))
    elif has_city:
        raise ValueError('旧版原生世界不能包含城市配方或远景')
