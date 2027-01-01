"""按锁定清单下载、离线制作或对已生成的独立副本离屏拍摄。"""
import argparse
from importlib import import_module
from pathlib import Path
import tempfile

from ..build.__main__ import index, read
from ..build.offscreen import render
from .acquire import fetch
from .pipeline import finish, prepare


def make_sample(args, manifest):
    try:
        scene = import_module('tools.real_district.districts.' + args.code)
    except ModuleNotFoundError as error:
        raise ValueError(f'请先安装对应的街区精修模块 {args.code}') from error
    dest = args.output.resolve()
    if dest.exists():
        raise FileExistsError('只允许创建新的制作目录')
    dest.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='.building-', dir=dest.parent) as tmp:
        folder = Path(tmp) / 'prepared'
        stage = prepare(args.bridge, folder, scene, manifest, args.cache)
        patch = read(args.patch) if args.patch else None
        info = finish(args.bridge, folder, scene, *stage, patch=patch)
        folder.rename(dest)
    print(dest / 'world', info['entries'], info['edits'], info['access'])


def shoot(args, manifest):
    folder = args.folder.resolve()
    info = read(folder / 'result.json')
    if read(folder / 'inputs.json') != manifest or index(folder / 'world') != info['files']:
        raise ValueError('样板来源或成品已变动')
    poses = info['views']
    schedule = [('street', 12), ('above', 12), ('night' if 'night' in poses else 'street', 0)]
    render(args.game, folder / 'world', args.output, [], [], poses=poses, schedule=schedule)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('code', choices='cn tw hk gb fr de us'.split())
    commands = parser.add_subparsers(dest='command', required=True)
    get = commands.add_parser('fetch', help='显式联网，只取小窗快照')
    get.add_argument('cache', type=Path)
    build = commands.add_parser('build', help='离线生成原生底图和试玩副本')
    build.add_argument('cache', type=Path)
    build.add_argument('bridge', type=Path)
    build.add_argument('output', type=Path)
    build.add_argument('--patch', type=Path)
    shots = commands.add_parser('shots', help='使用独立副本拍摄街道、俯视、夜景')
    shots.add_argument('folder', type=Path)
    shots.add_argument('game', type=Path)
    shots.add_argument('output', type=Path)
    args = parser.parse_args()
    manifest = read(Path(__file__).with_name(args.code + '.json'))
    if args.command == 'fetch':
        current = fetch(args.cache, manifest['center'])
        if current['files'] != manifest['files']:
            raise ValueError('上游文件已变更，核对源版本或恢复已归档文件')
        print('快照已校验', len(current['files']))
    elif args.command == 'build':
        make_sample(args, manifest)
    else:
        shoot(args, manifest)


if __name__ == '__main__':
    main()
