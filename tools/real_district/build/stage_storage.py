"""在私有制作暂存中复用不可变的原生区域文件。"""
from hashlib import file_digest
import os
from pathlib import Path
import re
import stat
from tempfile import TemporaryDirectory

from .progress import counted

_STUBS = (b'mw-world-save 2\nlayout manifest\n', b'mw-world-save 3\nlayout manifest\n')
_IMMUTABLE = re.compile(r'(?:r\.-?[0-9]+\.-?[0-9]+\.-?[0-9]+\.[0-9]+\.mwr|'
                        r'city\.-?[0-9]+\.-?[0-9]+\.mwc)\Z')


def _link_like(path):
    return path.is_symlink() or getattr(path, 'is_junction', lambda: False)()


def _generational(folder):
    stub = folder / 'world.txt'
    if _link_like(folder) or _link_like(stub) or not stub.is_file():
        return False
    with stub.open('rb') as stream:
        return stream.read(max(map(len, _STUBS)) + 1) in _STUBS


def _hash(path):
    with path.open('rb') as stream:
        return file_digest(stream, 'sha256').hexdigest()


def _link_once(source, destination, candidate):
    try:
        os.link(source, candidate)
    except OSError:
        return False
    try:
        candidate.replace(destination)
    except OSError:
        return False
    finally:
        candidate.unlink(missing_ok=True)
    return True


def deduplicate_worlds(stage, hashes):
    """只合并制作目录中的同名只读区域，返回本次复用文件数和字节数。"""
    if _link_like(stage) or (stage / 'seal.json').exists():
        raise ValueError('只能在私有且尚未封存的制作目录中复用区域')
    base, world = stage / 'base', stage / 'world'
    if not (_generational(base) and _generational(world)):
        return 0, 0
    count, size = 0, 0
    candidates = [(name, expected) for name, expected in hashes.items() if _IMMUTABLE.fullmatch(name)]
    with TemporaryDirectory(prefix='.region-links-', dir=stage) as temp:
        candidate = Path(temp) / 'region'
        for name, expected in counted(candidates, len(candidates), '核对只读区域', 65, 65):
            source, dest = base / name, world / name
            if _link_like(source) or _link_like(dest) or not source.is_file():
                continue
            prior, current = source.stat(), dest.stat()
            if (not stat.S_ISREG(current.st_mode) or prior.st_size != current.st_size
                    or os.path.samestat(prior, current)):
                continue
            if _hash(source) != expected or _hash(dest) != expected:
                continue
            if not _link_once(source, dest, candidate):
                # 文件系统不支持或被其他进程占用。原有独立副本具备相同内容。
                break
            count += 1
            size += current.st_size
    return count, size
