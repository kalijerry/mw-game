"""从发布包的独立副本离屏拍照。不打开游戏窗口，不使用控制探针和键鼠输入。"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

if __package__:
    from .capture_wait import capture
else:
    from capture_wait import capture

# 相机实际坐标，偏航以正北为零，俯仰向上为正。
VIEWS = {
    "crossing": (13.5, 65.6, 17.5, -24, 10),
    "window": (0.5, 71.6, -31.5, 180, -13),
    "above": (-5.5, 134, 67.5, 5, -45),
}


def camera(name, hour, poses=VIEWS):
    x, y, z, yaw, pitch = poses[name]
    return f"{name}-{hour:02d} {x-0.5} {y-64.5} {z-0.5} {yaw} {pitch} {hour}"


def render(game, world, output, views, hours, tier="high", *, poses=VIEWS, schedule=None, timeout=None):
    game, world, output = map(Path.resolve, (game, world, output))
    if not game.is_file() or not (world / "world.txt").is_file():
        raise ValueError("需要客户端程序和包含 world.txt 的原生世界目录")
    if world == output or world in output.parents:
        raise ValueError("输出目录不能放在存档内")
    if schedule is None:
        schedule = [(name, hour) for name in views for hour in hours]
    if not schedule or not all(name.isascii() and name.isalnum() and hour in range(24) for name, hour in schedule):
        raise ValueError("机位名或时段不合法")
    rows = [camera(name, hour, poses) for name, hour in schedule]
    if any(p.is_symlink() for p in world.rglob("*")):
        raise ValueError("存档副本中不允许有符号链接")
    output.mkdir(parents=True)
    with tempfile.TemporaryDirectory(prefix=".snapshot-", dir=output) as temp:
        work = Path(temp)
        saved = work / "scene"
        shutil.copytree(world, saved)
        (saved / "campus-views.txt").write_text("\n".join(rows), encoding="ascii")
        env = {k: v for k, v in os.environ.items() if not k.upper().startswith("MW_")}
        env.update(MW_CAMPUS=str(saved), MW_SAVE_DIR=str(work / "profile"),
                   MW_VIEW="14,8", MW_SIZE="1920x1080",
                   TMP=str(work), TEMP=str(work), TMPDIR=str(work))
        profile = work / "profile"
        profile.mkdir()
        env.update(APPDATA=str(profile), LOCALAPPDATA=str(profile))
        command = [str(game), "--snapshot", str(output / "district.png"), "--" + tier]
        paths = [output / f"district-{row.split()[0]}.png" for row in rows]
        capture(command, paths, timeout, env=env, cwd=game.parent,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        for row in rows:
            image = output / f"district-{row.split()[0]}.png"
            with image.open("rb") as png:
                if png.read(8) != b"\x89PNG\r\n\x1a\n" or image.stat().st_size < 1024:
                    raise ValueError(f"离屏出图失败 {image}")
            print(image)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("game", type=Path)
    parser.add_argument("world", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--views", nargs="+", choices=VIEWS, default=list(VIEWS))
    parser.add_argument("--hours", nargs="+", type=int, choices=range(24), default=[12, 0])
    parser.add_argument("--tier", choices=["medium", "high", "top", "cinema"], default="high")
    args = parser.parse_args()
    render(args.game, args.world, args.output, args.views, args.hours, args.tier)


if __name__ == "__main__":
    main()
