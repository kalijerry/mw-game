"""把已封存的街区交付为单人世界，保留已导入世界内的玩家进度。"""
from itertools import count
import json
import os
from pathlib import Path
import re
import stat
from tempfile import TemporaryDirectory
from unicodedata import category

from .bundle import checked_world, digest, directory, ordinary_file, path_state, read_object, sha256_stream
from .native import check_native
from .publish import rename_new

__all__ = ['default_save_dir', 'install']

_RECEIPT = '.district-import.json'


def default_save_dir(game: Path) -> Path:
    """按常规 Windows 桌面客户端规则定位存档根，客户端从程序所在目录启动。"""
    if 'MW_NO_SAVE' in os.environ:
        raise ValueError('客户端已设置 MW_NO_SAVE，单人存档列表不可用')
    override = os.environ.get('MW_SAVE_DIR')
    if override is not None:
        if not override:
            raise ValueError('MW_SAVE_DIR 为空，请指定存档根目录')
        return Path(game).absolute().parent / override
    local = os.environ.get('LOCALAPPDATA')
    if not local or not Path(local).is_absolute():
        raise ValueError('找不到 Windows 用户数据目录，请指定存档根目录')
    return Path(local) / 'mw-game'


def _occupied(path):
    try:
        path.lstat()
    except FileNotFoundError:
        return False
    return True


def _same_import(path, receipt):
    try:
        if not stat.S_ISDIR(path_state(path).st_mode):
            return False
        ordinary_file(path / 'world.txt')
        return read_object(path / _RECEIPT) == receipt
    except (FileNotFoundError, NotADirectoryError, PermissionError, ValueError):
        return False


def _copy_world(source, files, target, receipt):
    target.mkdir()
    for name, sha in files.items():
        original = source / name
        ordinary_file(original)
        with original.open('rb') as reader, (target / name).open('xb') as writer:
            if sha256_stream(reader, writer) != sha:
                raise ValueError(f'复制时封存文件已变化 {original}')
            writer.flush()
            os.fsync(writer.fileno())
    with (target / _RECEIPT).open('x', encoding='utf-8') as stream:
        json.dump(receipt, stream, sort_keys=True)
        stream.flush()
        os.fsync(stream.fileno())


def install(package: Path, save_root: Path, slug: str) -> Path:
    """校验封存包，安全交付指定街区并返回世界路径。相同内容复用原有世界。"""
    if not isinstance(slug, str) or not re.fullmatch('[a-z]{2}(?:_[a-z][a-z0-9_]{0,39})?', slug):
        raise ValueError('街区标识不合法')
    package, save_root = Path(package).absolute(), Path(save_root).absolute()
    worlds = save_root / 'worlds'
    directory(package)
    directory(worlds, missing_ok=True)
    package_real, save_real = package.resolve(), save_root.resolve()
    if package_real.is_relative_to(save_real) or save_real.is_relative_to(package_real):
        raise ValueError('封存包和目标存档根须使用独立目录')
    source, files, info = checked_world(package, slug)
    check_native(source, files, info)

    receipt = {'schema': 1, 'slug': slug, 'version': info['version'], 'content': digest(files)}
    directory(worlds, create=True)
    # 保留玩家重命名后的副本，也避免之前有同名占位、之后占位被删时重复导入。
    for existing in sorted(worlds.iterdir()):
        name = existing.name
        if (not name.startswith('.') and '\\' not in name
                and not any(category(char) == 'Cc' for char in name) and _same_import(existing, receipt)):
            return existing

    base = f'district-{slug}-{receipt["content"][:16]}'
    # 客户端“继续游戏”会看到 worlds 下的隐藏目录，因此暂存于其父目录。
    with TemporaryDirectory(prefix='.district-stage-', dir=save_root) as temporary:
        target = Path(temporary) / 'world'
        _copy_world(source, files, target, receipt)
        for number in count(1):
            dest = worlds / (base if number == 1 else f'{base}-{number}')
            if not _occupied(dest):
                directory(worlds)
                try:
                    rename_new(target, dest)
                    return dest
                except OSError:
                    if not _occupied(dest):
                        raise
            if _same_import(dest, receipt):
                return dest
