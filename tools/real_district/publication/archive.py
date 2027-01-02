"""公开导出从已批准的只读制作目录开始，不访问玩家存档。"""
from hashlib import sha256
from pathlib import Path
from shutil import copyfile
import os
import stat
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from ..build.stage_storage import _IMMUTABLE
from ..importer.native import check_native
from ..production.storage import code, digest, file_hash, publish, read, verified
from ..regions.extent import LEGACY, bounds, field
from .layers import freeze
from .rights import audit, notices

TAG = 'map-districts'


def approved(data, evidence):
    key = verified(data, data.parent.name)
    spec = read(data/'inputs.json')
    result = read(data/'result.json')
    slug = code(data.parent.parent.name)
    capture = read(evidence/'capture.json')
    tag = digest([key, capture['game'], capture['tier'], '1920x1080'])
    token = verified(evidence, tag)
    review = read(evidence.parent/'accepted.json')
    checks = read(data/'audit.json')
    if (review['token'] != token or review['slug'] != slug or not review['note'].strip()
            or len(capture['images']) != 3 or capture['views'] != result['views']
            or checks['version'] != result['version'] or checks['walk']['ok'] is not True
            or checks['walk']['ticks'] <= 0 or checks['readback'][0] != result['spawn']
            or spec.get('slug', slug) != slug or spec.get('name', result['name']) != result['name']):
        raise ValueError('需要当前世界的实走和逐图复核记录')
    if any(not k or Path(k).name != k or '/' in k or '\\' in k or k.startswith('state.')
           for k in result['files']):
        raise ValueError('存档中包含额外状态或非法文件名')
    result['expected_bounds'] = bounds(field(spec.get('extent_m', LEGACY)))
    return slug, spec, result, token, key


def portable_world(data, files, target):
    """制作端只允许同一阶段底图和成品共享区域。导入校验仍然只接受普通副本。"""
    world = data/'world'
    shared = False
    for name in files:
        if not name or name in ('.', '..') or name != Path(name).name or any(c in name for c in '/\\:'):
            raise ValueError('世界文件名非法')
        entry = (world/name).lstat()
        if (not stat.S_ISREG(entry.st_mode)
                or getattr(entry, 'st_file_attributes', 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT):
            raise ValueError('只允许普通世界文件')
        if entry.st_nlink == 1:
            continue
        if (entry.st_nlink != 2 or not _IMMUTABLE.fullmatch(name)
                or not os.path.samestat(entry, (data/'base'/name).lstat())):
            raise ValueError('区域链接不属于本次底图')
        shared = True
    if not shared:
        return world
    target.mkdir()
    for name in files:
        copyfile(world/name, target/name)
    return target


def instructions(name, folder):
    return f"""街区试玩 · {name}

将 {folder} 整个目录放进游戏存档根目录的 worlds 文件夹，保留 world.txt 所在层级。
Windows 默认在 %LOCALAPPDATA%\\mw-game\\worlds。使用自定义存档时请以实际设置为准。
已有同名世界时请勿覆盖。重新进入单人世界列表。不要将整个压缩包当作存档。

数据来源见 SOURCE.txt，分层许可和高程原图清单见 LICENSES.json。
SHA256SUMS 记录包内各文件的校验值。地图及高度经过近似处理，不能用于导航或测量。

离线重建
rebuild/features.json 是机器可读的地物数据库，含道路、水域、绿地、建筑轮廓和生成高度。
地物使用选区中心为原点的米制坐标，向东为正 X，向南为正 Z。terrain.npy 是按 Z、X 排列的高程米值。
inputs.json 记录选区、上游版本和摘要。generation.json 记录出生点和底图摘要，patch.json 单独保存精修操作。
使用包含 publication 模块的仓库版本，在仓库根目录按 tools/real_district/studio/README.md
准备 Python 3.12、固定版本依赖和本机构建的 district 建档工具。无需再次访问地图服务。
python -B -m tools.real_district.publication.rebuild <解压目录>/rebuild <建档工具路径> <新目录>
程序核对自动底图摘要和入口数，再应用精修。生成的 world 目录是可玩的副本。
"""


def pack(path, world, files, docs, folder, update):
    hashes = {}

    def put(name, content):
        entry = ZipInfo(name)
        entry.compress_type = ZIP_DEFLATED
        entry.external_attr = 0o100644 << 16
        with archive.open(entry, 'w', force_zip64=True) as target:
            hasher = sha256()
            if isinstance(content, bytes):
                hasher.update(content)
                target.write(content)
            else:
                with content.open('rb') as source:
                    for block in iter(lambda: source.read(1024*1024), b''):
                        hasher.update(block)
                        target.write(block)
        hashes[name] = hasher.hexdigest()
        return hashes[name]

    with ZipFile(path, 'x') as archive:
        for file in sorted(docs.rglob('*')):
            if file.is_file():
                put(file.relative_to(docs).as_posix(), file)
        for i, name in enumerate(sorted(files), 1):
            if name == 'SOURCE.txt':
                put(folder+'/'+name, docs/'SOURCE.txt')
            elif put(folder+'/'+name, world/name) != files[name]:
                raise ValueError('打包时世界文件已变化')
            if i % 100 == 0:
                update(f'打包世界 {i} / {len(files)}', 70 + 28*i//len(files))
        put('SHA256SUMS', ''.join(f'{value}  {key}\n' for key, value in sorted(hashes.items())).encode())


def export(data, evidence, cache, destination, update):
    if destination.exists():
        raise FileExistsError(f'此版本已导出，请先查阅已有地图包 {destination}')
    update('核验制作封存和实走凭据', 5)
    slug, spec, result, token, key = approved(data, evidence)
    update('联网核对高程来源', 15)
    manifest = audit(spec, update)
    manifest.update(name=result['name'], base=result['version'], review=token)
    update('核对原生存档', 36)
    with publish(destination) as stage, TemporaryDirectory(dir=stage.parent) as temp:
        world = portable_world(data, result['files'], Path(temp)/'world')
        check_native(world, result['files'], result)
        docs = Path(temp)/'docs'
        rebuild = docs/'rebuild'
        rebuild.mkdir(parents=True)
        update('分离地物数据库、地形网格与精修层', 50)
        freeze(data, cache, rebuild, Path(temp))
        if verified(data, data.parent.name) != key:
            raise ValueError('导出时制作结果已变化')
        source = notices(docs, manifest)
        for parent in (docs, rebuild):
            (parent/'SOURCE.txt').write_bytes(source)
        folder = 'district-' + slug + '-' + token[:12]
        (docs/'README.txt').write_text(instructions(result['name'], folder), encoding='utf-8')
        stage.mkdir()
        archive = stage/(folder+'.zip')
        update('压缩独立重建资料', 68)
        pack(archive, world, result['files'], docs, folder, update)
        (stage/(archive.name+'.sha256')).write_text(file_hash(archive)+'  '+archive.name+'\n', encoding='ascii')
    update('公开包已就绪，尚未上传', 100)
    return destination
