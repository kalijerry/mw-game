"""入口记录按栋流式保存，可逐栋读取普通或压缩 JSON 数组。"""
from collections.abc import Sized
import gzip
import json
import re

from .progress import counted

COMPRESSED = 'entrances.json.gz'
LEGACY = 'entrances.json'
_CHUNK = 64 * 1024
_WHITESPACE = re.compile(r'[ \t\r\n]*')
_OBJECT_MARKS = re.compile(r'["{}\\]')


def entrance_path(folder):
    packed = folder / COMPRESSED
    return packed if packed.exists() or packed.is_symlink() else folder / LEGACY


def json_bytes(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(',', ':'),
                      allow_nan=False).encode('utf-8')


def write_entrances(folder, doors):
    path = folder / COMPRESSED
    if (folder / LEGACY).exists():
        raise FileExistsError(folder / LEGACY)
    output = path.open('xb')
    try:
        with output, gzip.GzipFile(filename='', fileobj=output, mode='wb', compresslevel=1, mtime=0) as packed:
            packed.write(b'[\n')
            rows = counted(doors, len(doors), '压缩入口记录', 48, 49) if isinstance(doors, Sized) else doors
            for i, door in enumerate(rows):
                if i:
                    packed.write(b',\n')
                packed.write(json_bytes(door))
            packed.write(b'\n]\n')
    except BaseException:
        path.unlink(missing_ok=True)
        raise
    return path


class _ArrayReader:
    def __init__(self, stream):
        self.stream = stream
        self.data = ''
        self.pos = 0

    def _fill(self):
        self.data = self.stream.read(_CHUNK)
        self.pos = 0
        return bool(self.data)

    def symbol(self):
        while True:
            self.pos = _WHITESPACE.match(self.data, self.pos).end()
            if self.pos < len(self.data):
                char = self.data[self.pos]
                self.pos += 1
                return char
            if not self._fill():
                return ''

    def object(self):
        start = self.pos - 1
        depth, quoted, escaped = 0, False, -1
        parts = []
        while True:
            for match in _OBJECT_MARKS.finditer(self.data, start):
                pos = match.start()
                mark = match[0]
                if pos == escaped:
                    continue
                if mark == '"':
                    quoted = not quoted
                elif quoted:
                    if mark == '\\':
                        escaped = pos + 1
                elif mark == '{':
                    depth += 1
                elif mark == '}':
                    depth -= 1
                    if not depth:
                        self.pos = pos + 1
                        parts.append(self.data[start:self.pos])
                        return json.loads(''.join(parts))
            parts.append(self.data[start:])
            escaped = 0 if escaped == len(self.data) else -1
            if not self._fill():
                raise ValueError('入口记录意外结束')
            start = 0


def iter_entrances(folder):
    path = entrance_path(folder)
    opener = gzip.open if path.name == COMPRESSED else open
    with opener(path, 'rt', encoding='utf-8-sig') as stream:
        reader = _ArrayReader(stream)
        if reader.symbol() != '[':
            raise ValueError('入口记录应为 JSON 数组')
        char = reader.symbol()
        if char != ']':
            while True:
                if char != '{':
                    raise ValueError('入口记录应为 JSON 对象')
                yield reader.object()
                delimiter = reader.symbol()
                if delimiter == ']':
                    break
                if delimiter != ',':
                    raise ValueError('入口数组缺少分隔符')
                char = reader.symbol()
        if reader.symbol():
            raise ValueError('入口数组之后存在额外数据')
