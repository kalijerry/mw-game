"""把一批原始序列压成每段一个 npz：半精度、深度换成视距。用法：pack.py 原始目录 输出目录"""
import json, sys, shutil
from pathlib import Path
import numpy as np
src, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
for man in sorted(src.rglob('manifest.json')):
    m = json.loads(man.read_text()); W, H = m['display']; w, h = m['render']
    r = {k: [] for k in ('color','depth','motion','reactive','reference','general','own')}
    for i, f in enumerate(m['frames']):
        p = man.parent / f'{i:04d}'
        def rd(n, t, ww, hh, c): return np.fromfile(p/n, t).reshape(hh, ww, c)
        r['color'].append(rd('color.rgba16f','<f2',w,h,4)[...,:3])
        d = rd('depth.f32','<f4',w,h,1)[...,0]
        r['depth'].append((f['near']*f['far']/(f['far']-d*(f['far']-f['near']))).astype(np.float16))
        r['motion'].append(rd('motion.rg16f','<f2',w,h,2))
        r['reactive'].append(rd('reactive.r8','u1',w,h,1)[...,0])
        r['reference'].append(rd('reference.rgb32f','<f4',W,H,3).astype(np.float16))
        r['general'].append(rd('general.rgba16f','<f2',W,H,4)[...,:3])
        r['own'].append(rd('own.rgba16f','<f2',W,H,4)[...,:3])
    name = f"{m['scene']}-{m['seed']}-{m['path']}.npz"
    np.savez(out/name, **{k: np.stack(v) for k, v in r.items()},
             jitter=np.array([f['jitter'] for f in m['frames']], np.float32),
             exposure=np.array([f['exposure'] for f in m['frames']], np.float32))
shutil.rmtree(src)
