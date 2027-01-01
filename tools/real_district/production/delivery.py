"""只交付经复核的副本。出图、玩家数据、输入留档严格分开。"""
from html import escape
import os
from pathlib import Path
from shutil import copyfile, copytree

from .jobs import accepted
from .storage import digest, file_hash, index, publish, read, seal, write

STYLE = """
*{box-sizing:border-box}body{background:#10171b;color:#eaf3f3;font:16px/1.6 system-ui,sans-serif;margin:0}
main{max-width:1320px;margin:auto;padding:4%}a{color:#89d3c4;text-decoration:none}p,figcaption{color:#b0c4c9}
small{color:#80d6c8;letter-spacing:.08em}nav{display:flex;gap:12px;flex-wrap:wrap;margin:28px 0}
nav a{padding:5px 14px;background:#24353e;border-radius:6px}section{border-top:1px solid #45616c;padding:16px 0 40px}
img{width:100%;aspect-ratio:16/9;display:block;border-radius:5px}figure{margin:0}
article{display:grid;grid-template-columns:repeat(3,1fr);gap:12px}figcaption{font-size:14px;margin-top:6px}
@media(max-width:800px){article{grid-template-columns:1fr}}
"""


def launch(dest, game, out):
    # 按最终路径生成相对定位。路径中的百分号不展开为用户环境变量。
    if os.name != 'nt':
        return
    try:
        relative = os.path.relpath(game.resolve(), dest.resolve())
    except ValueError:
        relative = str(game.resolve())
    if any(c in relative for c in '"\r\n'):
        raise ValueError('非法客户端路径')
    prefix = '' if Path(relative).is_absolute() else '%~dp0'
    location = prefix + relative.replace('%', '%%')
    lines = ['@echo off', 'setlocal DisableDelayedExpansion', 'chcp 65001 >nul',
             'set "MW_SAVE_DIR=%~dp0player"', f'set "GAME={location}"',
             'if not exist "%GAME%" (echo Missing client & pause & exit /b 1)',
             'if not exist "%MW_SAVE_DIR%\\worlds" (echo Missing saves & pause & exit /b 1)',
             'for %%G in ("%GAME%") do start "" /D "%%~dpG." "%%~fG"', 'endlocal']
    (out/'Play-Districts.cmd').write_bytes(('\r\n'.join(lines)+'\r\n').encode('utf-8'))


def item(slug, source, shots, review, dest):
    info = read(source/'result.json')
    width,depth = read(source/'inputs.json').get('extent_m',[500,500])
    base = read(source/'base-info.json')
    poses = read(shots/'capture.json')
    checks = read(source/'audit.json')
    scene = dest/'player'/'worlds'/('district-'+slug)
    copytree(source/'world', scene)
    if index(scene) != info['files']:
        raise ValueError(f'{slug} 游戏副本不完整')
    evidence = dest/'evidence'/slug
    evidence.mkdir(parents=True)
    for p in (source/'inputs.json', source/'audit.json', shots/'capture.json', source/'result.json'):
        copyfile(p, evidence/p.name)
    if (source/'height-report.json').is_file():
        copyfile(source/'height-report.json', evidence/'height-report.json')
    write(evidence/'review.json', review)
    name = escape(info['name'])
    sx, _, sz = info['spawn']
    dx, _, dz = checks['readback'][1]
    x, _, z, *_ = poses['views']['street']
    summary = dict(footprints=base['footprints'], estimated=base['estimated'],
                   clear_entries=checks['clear_entries'], steps=checks['access']['steps'])
    walk = checks.get('walk')
    movement = (f'自动实走到 {escape(walk["door"])}，{walk["ticks"]} 次移动更新。'
                if walk and walk.get('ok') else '没有自动实走记录。')
    html = [f'<section id="{slug}"><h2><small>{slug[:2].upper()}</small>　{name}</h2>',
            f'<p>选区 {int(width)} × {int(depth)} 米。源数据有 {base["footprints"]} 个建筑轮廓，其中 {base["estimated"]} 个采用估算。'
            f'　{checks["clear_entries"]} 个入口净空通过。{movement}</p>',
            f'<p>出生点 ({sx}, {sz})　·　街景取景点 ({int(x)}, {int(z)})　·　抽查入口 ({dx}, {dz})</p><article>']
    for i, image in enumerate(poses['images']):
        filename = image['file']
        if Path(filename).name != filename or not filename.endswith('.png'):
            raise ValueError('截图文件名异常')
        copyfile(shots/filename, evidence/filename)
        if file_hash(evidence/filename) != image['sha256']:
            raise ValueError('截图复制不完整')
        src = f'evidence/{slug}/{escape(filename, quote=True)}'
        label = ('日间街面', '俯视', '夜景')[i]
        html.append(f'<figure><a href="{src}"><img src="{src}" alt="{name} {label}" loading="lazy"></a>'
                    f'<figcaption>{label}</figcaption></figure>')
    html.append(f'</article><p><a href="evidence/{slug}/audit.json">入口记录</a>　'
                f'<a href="evidence/{slug}/inputs.json">输入清单</a>　'
                f'<a href="player/worlds/district-{slug}/SOURCE.txt">数据署名</a></p></section>')
    return ''.join(html), dict(name=info['name'], version=info['version'], review=review['token'],
                               game=poses['game'], tier=poses['tier'], **summary)


def deliver(args, slugs):
    sources, failures = {}, []
    for slug in slugs:
        try:
            sources[slug] = accepted(args, slug)
        except (ValueError, OSError, KeyError, TypeError) as error:
            failures.append(f'{slug} · {error}')
    if failures:
        raise SystemExit('这些街区缺少完整产物或本版复核记录，未写出试玩包\n' + '\n'.join(failures))
    output = args.output.resolve()
    if output.is_relative_to(args.work.resolve()):
        raise ValueError('试玩包应在制作目录外')
    with publish(output) as tmp:
        tmp.mkdir()
        launch(output, args.game, tmp)
        rows, nav, pages = {}, [], []
        for slug, (data, evidence, review) in sources.items():
            page, row = item(slug, data, evidence, review, tmp)
            rows[slug] = row
            nav.append(f'<a href="#{slug}">{escape(row["name"])}</a>')
            pages.append(page)
        page = ('<!doctype html><html lang="zh-CN"><meta charset="utf-8">'
                '<meta name="viewport" content="width=device-width, initial-scale=1">'
                '<title>现实街区 · 试玩与离屏实拍</title>'
                f'<style>{STYLE}</style><main><small>MW-GAME　 /　街区工坊</small>'
                f'<h1>现实街区 · {len(rows)} 份独立存档</h1>'
                '<p>Windows 下双击 Play-Districts.cmd 进入单人游戏。坐标按 X、Z 标注。点击图片查看离屏原图。</p>'
                '<p>本地制作样板。楼高、室内、桥梁和街道设施含推定或原创设计。高处可见有限边界。'
                '通行验收只覆盖抽查路线。外发前复核各地授权。</p>'
                f'<nav>{"".join(nav)}</nav>{"".join(pages)}'
                '<footer>© OpenStreetMap contributors · OpenFreeMap · © OpenMapTiles · Mapzen Terrain Tiles'
                '<p>完整署名和许可见各区数据署名。<a href="release.json">版本清单</a></p></footer>'
                '</main></html>')
        (tmp/'index.html').write_text(page, encoding='utf-8')
        write(tmp/'release.json', rows)
        seal(tmp, digest(rows))
    print(output)
