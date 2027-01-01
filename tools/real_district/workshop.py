"""从冻结清单批量重建、复拍，输出本地逐图复核页。只有 --sync 会联网。"""
import argparse
from concurrent.futures import ProcessPoolExecutor, as_completed
from copy import copy
from html import escape
from pathlib import Path
import sys

from .production.delivery import STYLE
from .production.jobs import task
from .production.storage import batch, json_line, read, verified

SCRIPT = """
const boxes=[...document.querySelectorAll('section[data-site]')];
function decisions(){
  const ok=boxes.filter(s=>s.querySelectorAll(':checked').length===3);
  document.querySelector('output').textContent=ok.length+' / '+boxes.length+' 组已复核';
  document.querySelector('button').disabled=!ok.length;
  return Object.fromEntries(ok.map(s=>[s.dataset.site,s.dataset.token]));
}
document.addEventListener('change',decisions);
document.querySelector('button').onclick=()=>{
  const file=new Blob([JSON.stringify(decisions(),null,2)],{type:'application/json'});
  const a=document.createElement('a');
  a.href=URL.createObjectURL(file);a.download='decisions.json';a.click();
  setTimeout(()=>URL.revokeObjectURL(a.href),1000);
};
decisions();
"""


def panel(slug, records):
    if 'error' in records:
        return f'<section><h2>{slug}</h2><strong>{escape(records["error"])}</strong></section>'
    data, folder = Path(records['data']), Path(records['evidence'])
    token = records['review_token']
    if verified(folder, folder.parent.name) != token:
        raise ValueError(f'{slug} 拍摄记录变动')
    info = read(data/'result.json')
    meta = read(data/'base-info.json')
    walk = read(data/'audit.json').get('walk')
    motion = (f'实走通过，进入 {escape(walk["door"])}，共 {walk["ticks"]} 次移动更新。'
              if walk and walk.get('ok') else '无实走记录。')
    row = read(folder/'capture.json')
    title = escape(info['name'])
    lines = [f'<section data-site="{slug}" data-token="{token}"><h2>{title}　<small>{slug}</small></h2>',
             f'<p>{meta["footprints"]} 个轮廓，{meta["estimated"]} 个估高。'
             f'{motion}精修 {info["edits"]} 格。'
             f'　<a href="{(data/"base.png").as_uri()}">自动层</a>　'
             f'<a href="{(data/"final.png").as_uri()}">精修层</a></p><article>']
    for image in row['images']:
        file = folder/image['file']
        src = file.as_uri()
        label = escape(image['pose'])
        warning = '　低对比度，检查遮挡或暗帧' if image['deviation'] < 10 else ''
        lines.append(f'<figure><a href="{src}" target="_blank" rel="noopener">'
                     f'<img src="{src}" loading="lazy" alt="{label}"></a>'
                     f'<label><input type="checkbox"> {label} · {image["hour"]:02d} 时已复核{warning}</label></figure>')
    lines.append('</article></section>')
    return ''.join(lines)


def review_page(path, slugs, records):
    sections = ''.join(panel(slug, records[slug]) for slug in slugs)
    page = ('<!doctype html><html lang="zh-CN"><meta charset="utf-8">'
            '<meta name="viewport" content="width=device-width,initial-scale=1">'
            f'<title>街区逐图复核</title><style>{STYLE}button{{padding:10px 18px}}</style>'
            '<main><h1>街区逐图复核</h1><p>点开原图，核对地标、镜头遮挡、断层、夜景和光照。'
            '只勾选通过的画面。每处三图齐全才会写入复核清单。未通过的街区请修正后重新生成。</p>'
            f'{sections}<output></output>　<button>导出通过清单</button></main><script>{SCRIPT}</script></html>')
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('x', encoding='utf-8') as stream:
        stream.write(page)


def stage(args, slugs, records, name, parallel=1):
    current = copy(args)
    current.command = name
    ready = [slug for slug in slugs if 'error' not in records[slug]]
    if not ready:
        return
    with ProcessPoolExecutor(max_workers=parallel) as workers:
        tasks = {workers.submit(task, current, s):s for s in ready}
        for future in as_completed(tasks):
            slug = tasks[future]
            try:
                result = future.result()
            except Exception as exc:
                result = dict(ok=False, slug=slug, error=str(exc))
            records[slug].update(result)
            print(json_line(dict(stage=name, **result)), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ('batch', 'work', 'cache', 'bridge', 'game', 'page'):
        parser.add_argument('--'+key, type=Path, required=True)
    parser.add_argument('--sync', action='store_true')
    parser.add_argument('--jobs', type=int, choices=range(1,9), default=3)
    parser.add_argument('--renders', type=int, choices=(1,2), default=1)
    parser.add_argument('--timeout', type=int, default=360)
    parser.add_argument('--patches', type=Path)
    parser.add_argument('--tier', choices=['medium','high','top','cinema'], default='high')
    args = parser.parse_args()
    if args.page.exists() or args.page.resolve().is_relative_to(args.work.resolve()):
        parser.error('请在工作缓存外使用新文件名')
    slugs = batch(args.batch)
    records = {s: {} for s in slugs}
    if args.sync:
        stage(args, slugs, records, 'sync')
    stage(args, slugs, records, 'build', args.jobs)
    stage(args, slugs, records, 'shots', args.renders)
    review_page(args.page, slugs, records)
    print(args.page)
    return int(any('error' in r for r in records.values()))


if __name__ == '__main__':
    sys.exit(main())
