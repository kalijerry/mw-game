"""批量制作独立街区。只有 sync 和 freeze 允许联网取图。"""
import argparse
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import sys

from . import catalog, jobs
from .storage import batch, code, json_line, read


def parser():
    cli = argparse.ArgumentParser(description=__doc__)
    sub = cli.add_subparsers(dest='command', required=True)
    lock = sub.add_parser('freeze')
    lock.add_argument('slug', type=code)
    lock.add_argument('--name', required=True)
    lock.add_argument('--center', nargs=2, type=float, required=True)
    lock.add_argument('--gain', type=float, required=True)
    lock.add_argument('--cache', type=Path, required=True)
    lock.add_argument('--output', type=Path, required=True)
    lock.add_argument('--inspect', type=Path)
    lock.add_argument('--reserve', nargs='*', default=[])
    lock.add_argument('--elevated', action='store_true')
    for stage in ('sync', 'check', 'build', 'shots', 'approve', 'pack'):
        cmd = sub.add_parser(stage)
        pick = cmd.add_mutually_exclusive_group(required=True)
        pick.add_argument('--batch', type=Path)
        pick.add_argument('--sites', type=code, nargs='+')
        if stage in ('check', 'sync', 'build'):
            cmd.add_argument('--cache', type=Path, required=True)
        if stage in ('build', 'shots', 'approve', 'pack'):
            cmd.add_argument('--work', type=Path, required=True)
            cmd.add_argument('--bridge', type=Path, required=True)
            cmd.add_argument('--patches', type=Path)
        if stage in ('shots', 'approve', 'pack'):
            cmd.add_argument('--game', type=Path, required=True)
            cmd.add_argument('--tier', choices=['medium', 'high', 'top', 'cinema'], default='high')
        if stage in ('build', 'shots'):
            cmd.add_argument('--jobs', type=int, choices=range(1, 3 if stage == 'shots' else 9), default=1)
        if stage == 'shots':
            cmd.add_argument('--timeout', type=int, default=360)
        if stage == 'approve':
            cmd.add_argument('--decisions', type=Path, required=True)
            cmd.add_argument('--note', required=True)
        if stage == 'pack':
            cmd.add_argument('--output', type=Path, required=True)
    return cli


def main():
    cli = parser()
    args = cli.parse_args()
    if args.command == 'freeze':
        catalog.freeze(args)
        return 0
    slugs = batch(args.batch) if args.batch else args.sites
    if len(slugs) != len(set(slugs)):
        cli.error('街区标识不能重复')
    if args.command == 'pack':
        from .delivery import deliver
        deliver(args, slugs)
        return 0
    if args.command == 'approve':
        args.decisions = read(args.decisions)
    failed = False
    with ProcessPoolExecutor(max_workers=getattr(args, 'jobs', 1)) as workers:
        pending = [workers.submit(jobs.task, args, slug) for slug in slugs]
        for future in pending:
            report = future.result()
            print(json_line(report), flush=True)
            failed |= not report['ok']
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
