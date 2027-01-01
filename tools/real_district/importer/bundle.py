"""校验制作流程交付的封存包和所选街区的证据。"""
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
import re
import stat


def digest(value):
    # 与 production.storage 的封存摘要编码一致。
    return sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def hex_digest(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value) is not None


def path_state(path):
    """检查单个路径，不跟随链接、目录联接或其他重解析点。"""
    result = path.lstat()
    if (stat.S_ISLNK(result.st_mode)
            or getattr(result, 'st_file_attributes', 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
            or stat.S_ISREG(result.st_mode) and result.st_nlink != 1):
        raise ValueError(f'不接受链接 {path}')
    return result


def directory(path, *, create=False, missing_ok=False):
    """逐级检查目录链，必要时逐级创建。"""
    if '..' in path.parts:
        raise ValueError(f'路径不能含父目录段 {path}')
    for parent in (*reversed(path.parents), path):
        try:
            result = path_state(parent)
        except FileNotFoundError:
            if missing_ok:
                return
            if not create:
                raise
            parent.mkdir(exist_ok=True)
            result = path_state(parent)
        if not stat.S_ISDIR(result.st_mode):
            raise ValueError(f'需要普通目录 {parent}')


def ordinary_file(path):
    if not stat.S_ISREG(path_state(path).st_mode):
        raise ValueError(f'需要普通文件 {path}')


def _unique_object(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError('清单包含重复键')
    return result


def read_object(path, expected=None):
    ordinary_file(path)
    data = path.read_bytes()
    if expected is not None and sha256(data).hexdigest() != expected:
        raise ValueError(f'封存文件已经变化 {path}')
    value = json.loads(data, object_pairs_hook=_unique_object)
    if not isinstance(value, dict):
        raise ValueError(f'需要对象格式的清单 {path}')
    return value


def index(root):
    """仅索引实际遍历到的文件，清单路径不参与寻址。"""
    result = {}
    pending = [root]
    while pending:
        folder = pending.pop()
        if not stat.S_ISDIR(path_state(folder).st_mode):
            raise ValueError(f'封存目录类型已变化 {folder}')
        for path in folder.iterdir():
            mode = path_state(path).st_mode
            if stat.S_ISDIR(mode):
                pending.append(path)
            elif stat.S_ISREG(mode):
                with path.open('rb') as stream:
                    result[path.relative_to(root).as_posix()] = sha256_stream(stream)
            else:
                raise ValueError(f'封存包包含特殊文件 {path}')
    return result


def sha256_stream(stream, target=None):
    sha = sha256()
    for chunk in iter(lambda: stream.read(1 << 20), b''):
        sha.update(chunk)
        if target is not None:
            target.write(chunk)
    return sha.hexdigest()


def _sources(inputs, slug, name):
    center = inputs['center']
    if (not isinstance(center, list) or len(center) != 2
            or not all(type(coord) in (int, float) and isfinite(coord) for coord in center)
            or not -90 <= center[0] <= 90 or not -180 <= center[1] <= 180):
        raise ValueError('来源中心坐标无效')
    if (len(slug) > 2 and (inputs.get('schema') != 1 or inputs.get('slug') != slug
                           or inputs.get('name') != name)):
        raise ValueError('来源的街区标识或显示名不符')
    files = inputs['files']
    if not isinstance(files, list) or not files:
        raise ValueError('来源图块清单为空')
    names = set()
    for item in files:
        filename = item['file']
        if (not re.fullmatch(r'[0-9]+-[0-9]+-[0-9]+\.(?:pbf|png)', filename)
                or filename in names or not hex_digest(item['sha256'])
                or type(item['size']) is not int or item['size'] <= 0
                or not item['url'].startswith('https://')):
            raise ValueError('来源图块记录无效')
        names.add(filename)
    if {Path(name).suffix for name in names} != {'.pbf', '.png'}:
        raise ValueError('缺少矢量或高程来源')


def _review(row, result, capture, review, audit, slug, sealed):
    if (not hex_digest(row['review']) or row['review'] != review['token']
            or review['slug'] != slug or not review['note'].strip()
            or not hex_digest(row['game']) or row['game'] != capture['game']
            or row['tier'] != capture['tier'] or result['views'] != capture['views']):
        raise ValueError('离屏画面与复核记录不一致')
    images = capture['images']
    night = 'night' if 'night' in capture['views'] else 'street'
    schedule = {(image['pose'], image['hour']) for image in images}
    if len(images) != 3 or schedule != {('street', 12), ('above', 12), (night, 0)}:
        raise ValueError('缺少应复核的三个机位')
    hashes = set()
    for shot in images:
        filename = f"district-{shot['pose']}-{shot['hour']:02d}.png"
        sha = shot['sha256']
        if shot['file'] != filename or sealed.get(f'evidence/{slug}/{filename}') != sha:
            raise ValueError('复核画面与封存文件不符')
        hashes.add(sha)
    if len(hashes) != 3:
        raise ValueError('复核画面重复')
    if (len(audit['readback']) != 3 or audit['readback'][0] != result['spawn']
            or row['version'] != audit['version'] or result['access'] != audit['access']
            or row['steps'] != audit['access']['steps'] or row['steps'] <= 0
            or row['clear_entries'] != audit['clear_entries'] or row['clear_entries'] <= 0):
        raise ValueError('原生读回记录与交付结果不一致')


def checked_world(package, slug):
    sealed = read_object(package / 'seal.json')
    actual = index(package)
    if actual.pop('seal.json', None) is None:
        raise ValueError('封存清单已移除')
    if actual != sealed.get('files') or 'release.json' not in actual:
        raise ValueError('封存包文件不完整或已变化')

    def read_sealed(name):
        return read_object(package / name, actual[name])

    try:
        releases = read_sealed('release.json')
        if sealed.get('key') != digest(releases) or slug not in releases:
            raise ValueError('发布清单校验失败或缺少所选街区')
        row = releases[slug]
        prefix = f'evidence/{slug}/'
        result = read_sealed(prefix + 'result.json')
        inputs = read_sealed(prefix + 'inputs.json')
        _sources(inputs, slug, row['name'])
        from ..regions.extent import bounds, field
        result['expected_bounds'] = bounds(field(inputs.get('extent_m',[500,500])))
        _review(row, result, read_sealed(prefix + 'capture.json'), read_sealed(prefix + 'review.json'),
                read_sealed(prefix + 'audit.json'), slug, actual)
        world = f'player/worlds/district-{slug}'
        files = {name[len(world) + 1:]: sha for name, sha in actual.items() if name.startswith(world + '/')}
        if (files != result['files'] or not {'world.txt', 'SOURCE.txt'} <= files.keys()
                or not hex_digest(row['version']) or row['version'] != result['version']
                or not row['name'].strip() or row['name'] != result['name']):
            raise ValueError('世界文件与发布清单不符')
        return package / world, files, result
    except (KeyError, TypeError, AttributeError, OverflowError) as error:
        raise ValueError('街区的封存或来源记录无效') from error
