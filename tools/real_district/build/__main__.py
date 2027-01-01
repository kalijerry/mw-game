"""按已锁定的本地归档制作街区。生成与发布分两次执行。"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import sys
import tempfile
import time

from . import cache, native, world as geometry
from .world import PALETTE, World
from .preview import draw

KEY = "district-v1"
SPAWN = [13, 64, 17]


def write(path, value):
    with path.open("x", encoding="utf-8") as stream:
        json.dump(value, stream, ensure_ascii=False, sort_keys=True, indent=2)


def read(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def index(directory):
    result = {}
    for path in directory.rglob("*"):
        if path.is_symlink():
            raise ValueError("制作目录内不能含符号链接")
        if path.is_file():
            with path.open("rb") as source:
                result[path.relative_to(directory).as_posix()] = hashlib.file_digest(source, "sha256").hexdigest()
    if "world.txt" not in result:
        raise ValueError("缺失原生世界")
    return result


def changed(before, after):
    if set(after) != {f"{x}_{z}" for x in range(-16, 16) for z in range(-16, 16)}:
        raise ValueError("底图有错位或缺块")
    return [key for key, value in after.items() if before.get(key) != value]


def target(root, name):
    if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_-]{0,62}", name):
        raise ValueError("版本名只使用字母、数字、短横和下划线")
    directory = root / name
    if directory.is_symlink():
        raise ValueError("版本目录不能是链接")
    return directory


def select(root, name):
    folder = target(root, name)
    info = read(folder / "manifest.json")
    saved = folder / "worlds" / "jp-shibuya"
    if info["format"] != KEY or not info["published"] or info["files"] != index(saved):
        raise ValueError("只有通过校验的成品可以切换")
    for path, sha in info["documents"].items():
        if Path(path).name != path or hashlib.sha256((folder / path).read_bytes()).hexdigest() != sha:
            raise ValueError("发布材料缺失或被修改")
    pointer = root / "district-current.json"
    if pointer.exists() and read(pointer).get("format") != KEY:
        raise ValueError("已有同名外部文件")
    with tempfile.NamedTemporaryFile(dir=root, delete=False, mode="w") as tmp:
        json.dump(dict(format=KEY, version=name), tmp)
    Path(tmp.name).replace(pointer)


def stage(args, folder):
    from tools.real_district import buildings, furniture, source, streets

    print("1/4 核验来源并解析归档", flush=True)
    release = source.RELEASE
    if not all(release.get(k) for k in ("attribution", "license", "license_url", "catalog", "sha256")):
        raise ValueError("发布记录缺少授权或摘要")
    recipe = cache.recipe([source, streets, buildings, furniture, geometry])
    meta = read(args.previous / "manifest.json") if args.previous else None
    if meta and (meta["format"] != KEY or digest([meta["inputs"], meta["columns"]]) != meta["version"]):
        raise ValueError("旧底图版本或分块清单损坏")
    reuse = (meta and args.patch and meta["inputs"].get("recipe") == recipe
             and meta["inputs"]["generator"] == KEY
             and meta["inputs"]["source"]["sha256"] == release["sha256"])
    world = World()
    if reuse:
        print("2/4 复用已核验的底图列", flush=True)
        if source.digest(args.archive) != release["sha256"]:
            raise ValueError("输入归档摘要不匹配")
        changed({}, meta["columns"])
        cache.restore(args.previous / "columns.zip", world, meta["columns"])
        terrain, inputs = meta["terrain"], meta["inputs"]
        for name in ("facilities.json", "entrances.json"):
            path = args.previous / name
            if hashlib.sha256(path.read_bytes()).hexdigest() != meta["documents"][name]:
                raise ValueError("底图对象记录已变动")
            shutil.copyfile(path, folder / name)
    else:
        data = source.load(args.archive, sha256=release["sha256"], version=release["version"])
        print("2/4 按统一标高生成路网、建筑和设施", flush=True)
        terrain = streets.generate(world, data)
        if terrain["terrain_gaps"] or len(world.surface) != 250000:
            raise ValueError("地形覆盖不足")
        doors = buildings.generate(world, data)
        props = furniture.generate(world, data, doors)
        inputs = dict(source=data["source"], palette=PALETTE, generator=KEY, seed=131132025, height=384, recipe=recipe)
        write(folder / "facilities.json", props)
        write(folder / "entrances.json", doors)
    hashes = world.hashes()
    world.version = digest([inputs, hashes])
    previous, old = "-", {}
    if args.previous:
        if meta["format"] != KEY or meta["base_files"] != index(args.previous / "base"):
            raise ValueError("旧底图发生变化，请全量重建")
        if meta["inputs"]["palette"] == PALETTE and meta["inputs"]["generator"] == KEY:
            previous, old = "seed", meta["columns"]
            shutil.copytree(args.previous / "base", folder / previous)
    dirty = changed(old, hashes)
    print(f"3/4 写入 {len(dirty)} 个底图区块柱", flush=True)
    native.save(args.bridge, folder / "base", world, SPAWN, dirty, previous)
    write(folder / "source.json", release)
    if previous != "-":
        (folder / previous).rename(folder.parent / "prior")
    cache.store(folder / "columns.zip", world)
    draw(world, folder / "base.png")
    info = dict(format=KEY, inputs=inputs, columns=hashes, version=world.version, terrain=terrain,
                base_files=index(folder / "base"), rebuilt=len(dirty), published=bool(args.patch))
    print("4/4 校验精修或准备工作副本", flush=True)
    if args.patch:
        from tools.real_district import edits

        patch = read(args.patch)
        edits.apply(world, patch)
        write(folder / "approved.json", patch)
        final = world.hashes()
        native.save(args.bridge, folder / "finished", world, SPAWN, changed(hashes, final), "base")
        published = folder / "worlds" / "jp-shibuya"
        published.parent.mkdir()
        (folder / "finished").rename(published)
        draw(world, folder / "final.png")
        source_note = (release["attribution"] + "\n" + release["catalog"] + "\n" +
                       release["url"] + "\nSHA-256 " + release["sha256"] + "\n" +
                       release["license"] + " " + release["license_url"] +
                       "\n已裁切、投影、格化并加入原创立面和推定室内。\n")
        (published / "SOURCE.txt").write_text(source_note, encoding="utf-8")
        info.update(files=index(published), final_columns=final, edits=len(patch["changes"]),
                    edited_columns=changed(hashes, final))
    else:
        if args.design:
            from tools.real_district import shibuya

            patch, route = shibuya.design(world, doors)
            write(folder / "proposal.json", patch)
            write(folder / "route.json", route)
        shutil.copytree(folder / "base", folder / "work" / "worlds" / "jp-shibuya")
    info["documents"] = {p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                         for p in folder.iterdir() if p.is_file()}
    write(folder / "manifest.json", info)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("version")
    parser.add_argument("--archive", type=Path)
    parser.add_argument("--bridge", type=Path)
    parser.add_argument("--previous", type=Path)
    actions = parser.add_mutually_exclusive_group()
    actions.add_argument("--design", action="store_true")
    actions.add_argument("--patch", type=Path)
    actions.add_argument("--select", action="store_true")
    args = parser.parse_args()
    root = args.root.resolve()
    if args.select:
        select(root, args.version)
        return
    if not args.archive or not args.bridge:
        parser.error("需要 --archive 和 --bridge")
    dest = target(root, args.version)
    if dest.exists():
        parser.error("拒绝覆盖现有版本或工作副本")
    start = time.monotonic()
    root.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".district-", dir=root) as tmp:
        folder = Path(tmp) / "output"
        folder.mkdir()
        stage(args, folder)
        folder.rename(dest)
    if args.patch:
        select(root, args.version)
    print(f"{dest}  {time.monotonic()-start:.2f} s")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, RuntimeError) as exc:
        sys.exit(f"制作失败，旧版保留。{exc}")
