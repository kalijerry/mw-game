"""复用同一冻结输入的体素列。只读取约定成员，禁止反序列化可执行对象。"""
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

from .world import HEIGHT


def recipe(modules):
    result = {}
    for module in modules:
        path = Path(module.__file__)
        files = sorted(path.parent.glob("*.py")) if path.name == "__init__.py" else [path]
        for file in files:
            code = file.read_bytes().replace(b"\r\n", b"\n")
            result[f"{module.__name__}/{file.name}"] = sha256(code).hexdigest()
    return result


def store(path, world):
    with ZipFile(path, "x", compression=ZIP_DEFLATED, compresslevel=1) as cache:
        for (x, z), data in sorted(world.tiles.items()):
            cache.writestr(f"{x}_{z}", data)


def restore(path, world, hashes):
    with ZipFile(path) as cache:
        if len(cache.infolist()) != len(hashes) or set(cache.namelist()) != set(hashes):
            raise ValueError("缓存柱清单不一致")
        for key, expected in hashes.items():
            if cache.getinfo(key).file_size != HEIGHT * 256:
                raise ValueError("缓存柱长度异常")
            data = cache.read(key)
            if sha256(data).hexdigest() != expected:
                raise ValueError("缓存柱摘要不一致")
            x, z = map(int, key.split("_"))
            world.tiles[x, z] = bytearray(data)
