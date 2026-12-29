#!/usr/bin/env python3
"""玩家人物模型包（`.zip`）离线检查器。只用 Python 标准库。

可单独运行：
    python3 -B tools/player_pack_check.py <模型包.zip>…

也被 `tools/entity_model.py check <模型包.zip>` 直接调用。"""
import json
import struct
import sys
import zipfile
import zlib
from pathlib import Path

from player_pack_bbmodel import SLOTS, VALID_ID, check_bbmodel
from rig_model_import import ModelError

MAX_ARCHIVE_BYTES = 4 * 1024 * 1024
MAX_ENTRIES = 64
MAX_META_BYTES = 16 * 1024
MAX_BBMODEL_BYTES = 1024 * 1024
MAX_PNG_BYTES = 512 * 1024
MAX_PNG_SIDE = 256
MAX_TOTAL_BYTES = 8 * 1024 * 1024
STYLES = ("smith", "ranger", "suit")
PNG_MAGIC = b"\x89PNG\r\n\x1a\n"


def _safe_name(name):
    if not name or name.startswith("/") or "\\" in name or "\x00" in name or ":" in name:
        return False
    trimmed = name.rstrip("/")
    return bool(trimmed) and all(s not in ("", ".", "..") for s in trimmed.split("/"))


def _slot_of(name):
    inner = name.removeprefix("textures/")
    if "/" in inner or not inner.endswith(".png"):
        return None
    stem = inner[:-4]
    return stem if stem in SLOTS else None


def _check_png(name, data):
    if len(data) < 24 or not data.startswith(PNG_MAGIC) or data[12:16] != b"IHDR":
        raise ModelError(f"贴图 {name} 不是有效的 PNG")
    width, height = struct.unpack(">II", data[16:24])
    if width == 0 or height == 0 or width > MAX_PNG_SIDE or height > MAX_PNG_SIDE:
        raise ModelError(f"贴图 {name} 尺寸 {width}x{height} 超出 1..={MAX_PNG_SIDE}")
    if width != height:
        raise ModelError(f"贴图 {name} 必须是正方形（当前 {width}x{height}）")
    off, saw_iend, idat = 8, False, bytearray()
    while off + 12 <= len(data):
        length = struct.unpack(">I", data[off:off + 4])[0]
        ctype = data[off + 4:off + 8]
        end = off + 8 + length + 4
        if end > len(data):
            raise ModelError(f"贴图 {name} 数据被截断")
        expected = struct.unpack(">I", data[end - 4:end])[0]
        if (zlib.crc32(data[off + 4:end - 4]) & 0xFFFFFFFF) != expected:
            raise ModelError(f"贴图 {name} 块 {ctype!r} 校验失败")
        if ctype == b"IDAT":
            idat.extend(data[off + 8:end - 4])
        off = end
        if ctype == b"IEND":
            saw_iend = True
            break
    if not saw_iend:
        raise ModelError(f"贴图 {name} 缺少 IEND 结束块")
    if not idat:
        raise ModelError(f"贴图 {name} 缺少 IDAT 像素块")
    limit = width * height * 8 + height + 1024
    try:
        dec = zlib.decompressobj()
        raw = dec.decompress(bytes(idat), limit)
        if dec.unconsumed_tail or not dec.eof or len(raw) == 0:
            raise ModelError(f"贴图 {name} IDAT 像素流不完整或超限")
    except zlib.error as err:
        raise ModelError(f"贴图 {name} IDAT 解压失败：{err}") from err


def _check_meta(data):
    try:
        meta = json.loads(data.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as err:
        raise ModelError(f"meta.json 无效：{err}") from err
    if not isinstance(meta, dict):
        raise ModelError("meta.json 根节点必须是对象")
    extra = set(meta) - {"format", "name", "author", "style", "replace"}
    if extra:
        raise ModelError(f"meta.json 含未知字段：{sorted(extra)[0]}")
    if "format" in meta and (isinstance(meta["format"], bool) or meta["format"] != 1):
        raise ModelError("meta.json 的 format 必须是 1")
    for field, limit in (("name", 32), ("author", 48)):
        val = meta.get(field)
        if not isinstance(val, str) or not val.strip() or len(val.strip()) > limit or any(ord(c) < 32 or ord(c) == 127 for c in val):
            raise ModelError(f"meta.json 的 {field} 必须是 1..={limit} 个可见字符")
    if meta.get("style", "smith") not in STYLES:
        raise ModelError(f"meta.json 的 style 必须是 {'/'.join(STYLES)} 之一")
    if not isinstance(meta.get("replace", True), bool):
        raise ModelError("meta.json 的 replace 必须是布尔值")
    return meta


def check_pack(path):
    """校验一个玩家人物模型包 `.zip` 文件，返回摘要字典。"""
    path = Path(path)
    if path.is_symlink() or not path.is_file():
        raise ModelError(f"{path.name}：不是普通文件")
    pack_id = path.stem
    if not VALID_ID.match(pack_id) or pack_id.startswith("local_") or pack_id in STYLES:
        raise ModelError(f"{path.name}：文件名须为 1..48 位小写英文/数字/_/-，不能以 local_ 开头或占用内置名")
    if path.stat().st_size > MAX_ARCHIVE_BYTES:
        raise ModelError(f"{path.name}：压缩包超过 {MAX_ARCHIVE_BYTES} 字节")
    try:
        zf = zipfile.ZipFile(path, "r")
    except (zipfile.BadZipFile, OSError) as err:
        raise ModelError(f"{path.name}：损坏的压缩包（{err}）") from err
    with zf:
        infos = zf.infolist()
        if len(infos) > MAX_ENTRIES:
            raise ModelError(f"{path.name}：条目数超过 {MAX_ENTRIES}")
        entries, total = {}, 0
        for info in infos:
            name = info.filename
            if info.flag_bits & 0x41:
                raise ModelError(f"{path.name}：不支持加密条目 {name}")
            ftype = (info.external_attr >> 16) & 0o170000
            if info.create_system in (3, 19) and ftype not in (0, 0o100000, 0o040000):
                raise ModelError(f"{path.name}：禁止符号链接或非常规文件 {name}")
            if not _safe_name(name):
                raise ModelError(f"{path.name}：不安全路径 {name}")
            if info.is_dir():
                continue
            if info.compress_type not in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED):
                raise ModelError(f"{path.name}：不支持的压缩方式 {info.compress_type}")
            if name in entries:
                raise ModelError(f"{path.name}：重复条目 {name}")
            if name == "meta.json":
                cap = MAX_META_BYTES
            elif "/" not in name and name.endswith(".bbmodel"):
                cap = MAX_BBMODEL_BYTES
            elif _slot_of(name) is not None:
                cap = MAX_PNG_BYTES
            else:
                raise ModelError(f"{path.name}：不允许的文件 {name}")
            with zf.open(info, "r") as stream:
                raw = stream.read(cap + 1)
            if len(raw) > cap or total + len(raw) > MAX_TOTAL_BYTES:
                raise ModelError(f"{path.name}：解压内容超过安全上限")
            total += len(raw)
            entries[name] = raw
    if "meta.json" not in entries:
        raise ModelError(f"{path.name}：缺少 meta.json")
    meta = _check_meta(entries["meta.json"])
    models = [(k, v) for k, v in entries.items() if "/" not in k and k.endswith(".bbmodel")]
    if len(models) != 1:
        raise ModelError(f"{path.name}：必须恰好包含 1 个 .bbmodel 文件，当前 {len(models)} 个")
    parts, joints = check_bbmodel(models[0][0], models[0][1])
    seen_slots = set()
    for name, raw in entries.items():
        slot = _slot_of(name)
        if slot is None:
            continue
        if slot in seen_slots:
            raise ModelError(f"{path.name}：重复贴图槽 {slot}")
        seen_slots.add(slot)
        _check_png(name, raw)
    if not seen_slots:
        raise ModelError(f"{path.name}：至少需要 1 张人物槽位贴图 PNG")
    return {"id": pack_id, "name": meta["name"], "author": meta["author"], "parts": parts, "joints": joints, "textures": len(seen_slots)}


def main(args):
    if not args:
        sys.exit(__doc__)
    for arg in args:
        try:
            info = check_pack(arg)
        except ModelError as err:
            sys.exit(str(err))
        print(f"{Path(arg).name}：可以导入，{info['parts']} 个部件，{info['joints']} 个关节，贴图 {info['textures']} 张（{info['name']} / {info['author']}）")


if __name__ == "__main__":
    main(sys.argv[1:])
