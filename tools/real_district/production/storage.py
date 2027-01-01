"""不可变阶段目录、内容校验和原子交付。"""
from contextlib import contextmanager
from hashlib import sha256
import json
from pathlib import Path
import re
from tempfile import TemporaryDirectory

from ..build.__main__ import digest, read, write


def file_hash(path):
    with path.open('rb') as source:
        h = sha256()
        for chunk in iter(lambda: source.read(1 << 20), b''):
            h.update(chunk)
        return h.hexdigest()


def code(value):
    if not isinstance(value, str) or not re.fullmatch('[a-z]{2}(?:_[a-z][a-z0-9_]{0,39})?', value):
        raise ValueError(f'街区标识不合法 {value!r}')
    return value


def batch(path):
    entries = read(path)
    if not isinstance(entries, list) or not entries:
        raise ValueError('批次必须是非空数组')
    values = [code(s) for s in entries]
    if len(values) != len(set(values)):
        raise ValueError('批次内的街区标识必须唯一')
    return values


@contextmanager
def publish(dest):
    if dest.is_symlink() or dest.exists():
        raise FileExistsError(f'只允许写入新目录 {dest}')
    dest.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix='.stage-', dir=dest.parent) as tmp:
        folder = Path(tmp) / 'output'
        yield folder
        if dest.exists() or dest.is_symlink():
            raise FileExistsError(dest)
        folder.rename(dest)


def index(folder):
    files = {}
    for p in folder.rglob('*'):
        if p.is_symlink() or getattr(p, 'is_junction', lambda: False)():
            raise ValueError(f'不接受链接 {p}')
        if p.is_file():
            files[p.relative_to(folder).as_posix()] = file_hash(p)
    return files


def seal(folder, key):
    files = index(folder)
    if not files or 'seal.json' in files:
        raise ValueError('未生成产物或重复封存')
    write(folder / 'seal.json', dict(key=key, files=files))


def verified(folder, key):
    if folder.is_symlink() or not folder.is_dir():
        raise ValueError(f'阶段缺失 {folder}')
    record = read(folder / 'seal.json')
    actual = index(folder)
    del actual['seal.json']
    if not actual or record.get('key') != key or actual != record.get('files'):
        raise ValueError(f'产物已变化或不完整 {folder}')
    return digest(record)


def has_stage(folder, key):
    if not folder.exists():
        return False
    verified(folder, key)
    return True


def json_line(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, allow_nan=False)
