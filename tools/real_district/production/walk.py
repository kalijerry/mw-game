"""运行只读原生步行验收，核对出生点及门内终点。"""
import json
from math import isfinite
import subprocess


def eligible(doors):
    selected = []
    for door in doors:
        x, z, dx, dz = (door[k] for k in ('x', 'z', 'dx', 'dz'))
        if abs(dx) + abs(dz) != 1:
            raise ValueError(f'入口门向无效 {door["id"]}')
        interior = door.get('interior')
        if interior is None or any((a, b) == (x-dx, z-dz) for a, b in interior):
            selected.append(door)
    if not selected:
        raise ValueError('没有可核对门内位置的入口')
    return selected


def position(point, x, z):
    return (isinstance(point, list) and len(point) == 3
            and all(type(p) in (int, float) and isfinite(p) for p in point)
            and abs(point[0] - x - 0.5) <= 0.15 and abs(point[2] - z - 0.5) <= 0.15)


def evidence(report, doors, spawn):
    choice = report.get('door_index')
    count = report.get('ticks')
    hz = report.get('tick_hz')
    if (report.get('ok') is not True or type(choice) is not int or not 0 <= choice < len(doors)
            or type(count) is not int or count <= 0 or type(hz) not in (int, float)
            or not isfinite(hz) or hz <= 0 or not isinstance(report.get('checkpoints'), list)):
        raise ValueError('原生实走凭据字段不完整')
    door = doors[choice]
    x, y, z, dx, dz = (door[k] for k in ('x', 'y', 'z', 'dx', 'dz'))
    sx, sy, sz = spawn
    checkpoints = report['checkpoints']
    if (report.get('spawn') != [sx+0.5, sy, sz+0.5]
            or report.get('target') != [x-dx+0.5, y, z-dz+0.5]
            or len(checkpoints) != 3 or any(not isinstance(p, dict) for p in checkpoints)
            or not all(type(p.get('tick')) is int for p in checkpoints)
            or not 0 <= checkpoints[0]['tick'] < checkpoints[1]['tick'] < checkpoints[2]['tick'] <= count
            or any(not position(p.get('feet'), x+s*dx, z+s*dz)
                   for p, s in zip(checkpoints, (1, 0, -1)))
            or abs(checkpoints[1]['feet'][1] - y) > 0.07 or abs(checkpoints[2]['feet'][1] - y) > 0.07
            or report.get('feet') != checkpoints[2]['feet']):
        raise ValueError(f'原生实走坐标不符 {door["id"]}')
    return dict(report, door=door['id']), door


def verify(bridge, world, doors, spawn):
    selected = eligible(doors)
    request = ''.join(f'{i} {d["x"]} {d["y"]} {d["z"]} {d["dx"]} {d["dz"]}\n'
                      for i, d in enumerate(selected))
    child = subprocess.run([bridge, 'walk', world], input=request, capture_output=True,
                           encoding='utf-8', errors='replace', timeout=300, check=False,
                           creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
    if child.returncode:
        raise ValueError(f'原生实走失败 {child.stderr.strip()} {child.stdout.strip()[:3000]}')
    try:
        report = json.loads(child.stdout)
    except ValueError as exc:
        raise ValueError('原生实走未返回有效凭据') from exc
    if not isinstance(report, dict):
        raise ValueError('原生实走未返回有效凭据')
    return evidence(report, selected, spawn)
