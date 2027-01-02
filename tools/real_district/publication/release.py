"""复核工坊导出包，显式指定 --upload 才向固定地图发布页追加附件。"""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
import re
from shutil import copyfile
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from .archive import TAG
from ..production.storage import file_hash

REPO = 'mw-game/mw-game'
DOCS = {'LICENSES.json', 'README.txt', 'SOURCE.txt', 'rebuild/SOURCE.txt', 'rebuild/features.json',
        'rebuild/generation.json', 'rebuild/inputs.json', 'rebuild/patch.json', 'rebuild/terrain.npy'}
WORLD = re.compile(r'world(?:\.\d+)?\.txt|SOURCE\.txt|cheats\.txt|save\.\d+\.manifest|city\.horizon|'
                   r'city\.-?\d+\.-?\d+\.mwc|r\.-?\d+\.-?\d+\.-?\d+\.\d+\.mw[rd]')


def required(archive, manifest):
    if 'format' not in manifest:
        if not manifest['terrain_sources'] or not {'features', 'schema'} < manifest['layers'].keys():
            raise ValueError('地物或高程许可缺失')
        return DOCS
    from .columns import FORMAT, validate
    from ..source import RELEASE
    recipe = json.loads(archive.read('rebuild/generation.json'))
    if (manifest['format'] != FORMAT or manifest['source'] != RELEASE
            or manifest['base'] != recipe['base'] or RELEASE['license'] != 'CC-BY-4.0'):
        raise ValueError('未登记的城市模型来源')
    validate(json.loads(archive.read('rebuild/inputs.json')), recipe)
    notice = archive.read('SOURCE.txt').decode()
    if any(RELEASE[key] not in notice for key in ('attribution', 'license_url', 'catalog', 'sha256')):
        raise ValueError('城市模型署名或许可声明不完整')
    return DOCS - {'rebuild/features.json', 'rebuild/terrain.npy'} | {'rebuild/columns.zip'}


def inspect(path):
    with ZipFile(path) as archive:
        files = set(archive.namelist())
        if 'LICENSES.json' not in files:
            raise ValueError('缺少许可登记')
        manifest = json.loads(archive.read('LICENSES.json'))
        docs = required(archive, manifest)
        if len(files) != len(archive.filelist) or not docs | {'SHA256SUMS'} <= files:
            raise ValueError('地图包中有重复文件或缺少重建资料')
        token = manifest['review']
        if not re.fullmatch('[0-9a-f]{64}', token):
            raise ValueError('许可或复核凭据不完整')
        folders = {name.split('/')[0] for name in files - docs - {'SHA256SUMS'}}
        if len(folders) != 1:
            raise ValueError('只能发布一个独立的世界')
        folder, = folders
        if not re.fullmatch(r'district-[a-z0-9_]+-' + token[:12], folder):
            raise ValueError('世界目录与复核凭据不符')
        prefix = folder+'/'
        if prefix+'world.txt' not in files or any(
                not WORLD.fullmatch(key.removeprefix(prefix)) for key in files - docs - {'SHA256SUMS'}):
            raise ValueError('含非公开文件或缺少存档')
        source = archive.read('SOURCE.txt')
        if not source.strip() or any(archive.read(k+'SOURCE.txt') != source for k in ('rebuild/', prefix)):
            raise ValueError('地图与重建资料署名不一致')
        sums = []
        for name in sorted(files - {'SHA256SUMS'}):
            with archive.open(name) as fp:
                hash_value = sha256()
                while block := fp.read(1024*1024):
                    hash_value.update(block)
            sums.append(f'{hash_value.hexdigest()}  {name}\n')
        if ''.join(sums).encode() != archive.read('SHA256SUMS'):
            raise ValueError('地图文件与导出记录不一致')
    return token


def release(source, alias, upload=False):
    if not re.fullmatch('[a-z][a-z0-9-]{1,47}', alias):
        raise ValueError('短名须为小写字母开头，可含数字和连字符')
    with TemporaryDirectory() as tmp:
        copy = Path(tmp)/'candidate.zip'
        copyfile(source, copy)
        sha = file_hash(copy)
        if source.with_suffix('.zip.sha256').read_text('ascii').strip() != f'{sha}  {source.name}':
            raise ValueError('压缩包与导出校验值不一致')
        token = inspect(copy)
        name = f'mw-district-{alias}-{token[:12]}.zip'
        print(name, sha)
        if upload:
            archive = copy.rename(copy.with_name(name))
            checksum = archive.with_suffix('.zip.sha256')
            checksum.write_text(f'{sha}  {name}\n', encoding='ascii')
            # 只追加，绝不传覆盖选项。已有版本或发布页缺失由命令行拒绝。
            subprocess.run(['gh', 'release', 'upload', TAG, str(archive), str(checksum),
                            '--repo', REPO], check=True)


if __name__ == '__main__':
    cli = ArgumentParser(description=__doc__)
    cli.add_argument('archive', type=Path)
    cli.add_argument('alias', help='地区或街区短名')
    cli.add_argument('--upload', action='store_true', help='向地图发布页追加压缩包和校验值')
    args = cli.parse_args()
    release(args.archive, args.alias, args.upload)
