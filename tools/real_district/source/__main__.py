"""Verify, stage and approve immutable source archives."""

from argparse import ArgumentParser
from contextlib import suppress
from pathlib import Path
from shutil import copyfileobj
from tempfile import NamedTemporaryFile
from urllib.request import Request, urlopen
import json
import os

from . import RELEASE, Region, digest, load


def _fetch(url, temporary, size):
    offset = temporary.stat().st_size if temporary.exists() else 0
    if offset == size:
        return
    if offset > size:
        offset = 0
    headers = {"Range": f"bytes={offset}-"} if offset else {}
    with urlopen(Request(url, headers=headers), timeout=30) as response:
        expected = f"bytes {offset}-{size - 1}/{size}"
        append = offset and response.status == 206 and response.headers.get("Content-Range") == expected
        if response.status != 200 and not append:
            raise ValueError("upstream returned an unexpected byte range")
        written = offset if append else 0
        with temporary.open("ab" if append else "wb") as handle:
            while chunk := response.read(1024 * 1024):
                written += len(chunk)
                if written > size:
                    raise ValueError("upstream archive exceeds pinned length")
                handle.write(chunk)


def stage(cache, release, local_path=None):
    cache = Path(cache)
    cache.mkdir(parents=True, exist_ok=True)
    sha = release["sha256"]
    size = release["bytes"]
    if len(sha) != 64 or any(ch not in "0123456789abcdef" for ch in sha):
        raise ValueError("pinned SHA-256 must contain 64 lowercase hexadecimal digits")
    archive = cache / f"{sha}.zip"
    if archive.exists():
        if archive.stat().st_size != size or digest(archive) != sha:
            raise ValueError("cached archive failed length or SHA-256 verification")
        return archive
    lock = cache / f"{sha}.lock"
    try:
        claim = lock.open("x")
    except FileExistsError as exc:
        raise ValueError(f"snapshot staging is already running (lock: {lock})") from exc
    with claim:
        pass
    temporary = archive.with_suffix(".part")
    try:
        if archive.exists():
            return stage(cache, release)
        if local_path:
            with open(local_path, "rb") as source, temporary.open("wb") as target:
                if os.fstat(source.fileno()).st_size != size:
                    raise ValueError("local archive has a different length from the pinned release")
                copyfileobj(source, target)
        else:
            _fetch(release["url"], temporary, size)
        if temporary.stat().st_size != size:
            raise ValueError("download incomplete; retry staging to resume")
        if digest(temporary) != sha:
            temporary.unlink()
            raise ValueError("staged archive SHA-256 mismatch")
        load(temporary, sha256=sha, version=release["version"])
        os.replace(temporary, archive)
        return archive
    finally:
        lock.unlink()


def approve(cache, release):
    cache = Path(cache)
    archive = cache / f"{release['sha256']}.zip"
    load(archive, sha256=release["sha256"], version=release["version"])
    with NamedTemporaryFile(dir=cache, mode="w", encoding="utf-8", delete=False) as pointer:
        json.dump({"archive": archive.name, "version": release["version"]}, pointer)
    try:
        os.replace(pointer.name, cache / "active.json")
    finally:
        with suppress(FileNotFoundError):
            os.unlink(pointer.name)


def main():
    parser = ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="operation", required=True)
    verify = commands.add_parser("verify")
    verify.add_argument("archive", type=Path)
    verify.add_argument("--sha256")
    verify.add_argument("--version")
    verify.add_argument("--origin", type=float, nargs=2, default=(35.6595, 139.7005))
    verify.add_argument("--half-width", type=int, default=250)
    verify.add_argument("--layers", nargs="+")
    verify.add_argument("--output", type=Path, help="write normalized objects to a new JSON file")
    for action in ("stage", "approve"):
        command = commands.add_parser(action)
        command.add_argument("cache", type=Path)
        command.add_argument("--release", type=Path)
        if action == "stage":
            command.add_argument("--local", type=Path)
    args = parser.parse_args()
    try:
        if args.operation == "verify":
            options = {"layers": args.layers} if args.layers else {}
            region = Region(*args.origin, half_width=args.half_width)
            data = load(args.archive, region=region, sha256=args.sha256, version=args.version, **options)
            if args.output:
                with args.output.open("x", encoding="utf-8") as output:
                    json.dump(data, output, ensure_ascii=False)
            print(json.dumps(data["source"], indent=2))
            return
        release = json.loads(args.release.read_text(encoding="utf-8")) if args.release else RELEASE
        if args.operation == "stage":
            print(stage(args.cache, release, args.local))
        else:
            approve(args.cache, release)
    except (KeyError, OSError, ValueError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
