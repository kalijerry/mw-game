"""离线检索预设与城市别名。联网只下载城市索引，不发送玩家输入。"""
from functools import lru_cache
from io import BytesIO
from pathlib import Path
from tempfile import NamedTemporaryFile
from urllib.request import Request, urlopen
from zipfile import ZipFile
import unicodedata

SOURCE = 'https://download.geonames.org/export/dump/cities15000.zip'
CREDIT = '城市索引 © GeoNames · CC BY 4.0'


def normalize(text):
    return ''.join(c for c in unicodedata.normalize('NFKD',text.casefold()) if c.isalnum())


def parse(blob):
    with ZipFile(BytesIO(blob)) as archive:
        info = archive.getinfo('cities15000.txt')
        if info.file_size > 64_000_000:
            raise ValueError('城市索引过大')
        lines = archive.read(info).decode('utf-8').splitlines()
    for line in lines:
        fields = line.split('\t')
        if len(fields) < 15:
            raise ValueError('城市索引不完整')
        name,ascii_name,others = fields[1:4]
        point = float(fields[4]),float(fields[5])
        if abs(point[0]) > 80 or abs(point[1]) > 179:
            continue
        aliases = tuple(filter(None,map(normalize,[name,ascii_name,*others.split(',')])))
        yield aliases,int(fields[14] or 0),f'{name}  ·  {fields[8]}',point


@lru_cache(maxsize=1)
def index(root, online):
    path = root/'cities15000.zip'
    if not path.is_file():
        if not online:
            return []
        req = Request(SOURCE,headers={'User-Agent':'mw-game-studio/1.0 (offline city index)'})
        with urlopen(req,timeout=25) as stream:
            blob = stream.read(15_000_001)
        if len(blob) > 15_000_000:
            raise ValueError('城市索引超出大小限制')
        rows = list(parse(blob))
        if not rows:
            raise ValueError('没有可检索的城市')
        root.mkdir(parents=True,exist_ok=True)
        with NamedTemporaryFile(dir=root,delete=False) as out:
            out.write(blob)
        Path(out.name).replace(path)
        return rows
    return list(parse(path.read_bytes()))


def results(query, sites, root, online):
    key = normalize(query)
    if not key:
        return []
    saved = [(name,point,slug) for slug,(name,point) in sites.items() if key in normalize(name)]
    found = []
    for aliases,population,title,point in index(root,online):
        if key in aliases:
            rank = 0
        elif any(a.startswith(key) for a in aliases):
            rank = 1
        else:
            continue
        found.append((rank,-population,title,point))
    return (saved+[(title,point,'') for _,_,title,point in sorted(found)[:10]])[:12]
