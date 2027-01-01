"""生成便携式桌面工坊。打包源场景和生产代码使缓存摘要可核对。"""
import argparse
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--bridge',required=True,type=Path)
    cli.add_argument('--output',required=True,type=Path)
    args = cli.parse_args()
    if args.output.exists() or not args.bridge.is_file() or args.bridge.name != 'district.exe':
        cli.error('需要新的输出目录和包含实走入口的 district.exe')
    root = Path(__file__).resolve().parents[1]
    base = args.output.resolve()
    base.parent.mkdir(parents=True,exist_ok=True)
    with TemporaryDirectory(dir=base.parent) as folder:
        temp = Path(folder)
        spec = [sys.executable,'-m','PyInstaller','--onedir','--windowed','--noupx',
                '--name','MW-District-Studio','--distpath',str(temp/'dist'),
                '--workpath',str(temp/'work'),'--specpath',str(temp),
                '--add-binary',f'{args.bridge.resolve()}:.','--exclude-module','tools',
                '--hidden-import','contextvars','--hidden-import','ctypes','--hidden-import','concurrent.futures.thread',
                '--hidden-import','PIL.ImageTk','--hidden-import','PIL.ImageStat',
                '--hidden-import','PIL.ImageFilter','--hidden-import','PIL.ImageOps',
                '--hidden-import','PIL.ImageDraw','--hidden-import','PIL.ImageFont',
                '--hidden-import','zipfile','--hidden-import','unicodedata',
                '--hidden-import','shapely.affinity','--hidden-import','shapely.ops',
                '--hidden-import','shapely.geometry','--hidden-import','shapely.strtree','--hidden-import','concurrent.futures.process',
                '--hidden-import','tkinter.filedialog','--hidden-import','tkinter.ttk','--hidden-import','tkinter.font',
                '--hidden-import','importlib.metadata','--hidden-import','urllib.request']
        for package in ('numpy','shapely','mercantile','mapbox_vector_tile','PIL'):
            spec += ['--hidden-import',package]
        for dist in ('numpy','shapely','mercantile','mapbox-vector-tile','pillow'):
            spec += ['--copy-metadata',dist]
        for name in ('production','studio','regions','build','buildings','districts','edits','furniture',
                     'importer','atlas','publication'):
            directory = root/name
            if not directory.exists():
                cli.error(f'制作工具不完整 {directory}')
            for file in directory.iterdir():
                if file.is_file() and file.suffix in ('.py','.md','.txt','.json') and not file.name.startswith('test_'):
                    spec += ['--add-data',f'{file}:tools/real_district/{name}']
        notice = root/'elevation/SOURCES.md'
        if notice.is_file():
            spec += ['--add-data',f'{notice}:tools/real_district/elevation']
        subprocess.run([*spec,str(root/'studio'/'__main__.py')],check=True)
        result = temp/'dist'/'MW-District-Studio'
        check = temp/'install.json'
        proc = subprocess.run([result/'MW-District-Studio.exe','--check',check],timeout=90)
        if proc.returncode or not check.is_file():
            log = check.with_suffix('.json.log')
            raise RuntimeError(log.read_text('utf-8') if log.exists() else '安装自检失败')
        result.rename(base)


if __name__ == '__main__':
    main()
