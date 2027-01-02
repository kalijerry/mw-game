"""滚动版组件的文件契约。只读取固定名称，不把归档当成目录直接展开。"""
import hashlib
import json
from pathlib import PurePosixPath
import re
import struct
import zipfile

EXE = "mw-game.exe"
DLL = "native/mw_native.dll"
BUILD = "native/build.json"
# 计划的文件名、显示层数和诊断模式与宿主的选择表一致。
PLAN_LAYOUT = {
    "native/default.ir.json": (1, False),
    "native/single.ir.json": (1, True),
    "native/stereo.ir.json": (2, False),
    "native/inspect.ir.json": (2, True),
}
PLANS = tuple(PLAN_LAYOUT)
GRANT = "licenses/renderer/renderer-license.md"
NOTICES = "licenses/renderer/third-party.txt"
INDEX = "第三方许可证.txt"
MIB = 1 << 20


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read_json(data):
    def unique(pairs):
        result = dict(pairs)
        require(len(result) == len(pairs), "清单字段重复")
        return result
    return json.loads(data, object_pairs_hook=unique)


def pe64(data, *, dll):
    require(data[:2] == b"MZ" and len(data) >= 64, "无效的桌面程序")
    offset = struct.unpack_from("<I", data, 60)[0]
    require(offset + 26 <= len(data) and data[offset:offset+6] == b"PE\0\0\x64\x86",
            "只接收 Windows x64 程序")
    flags, magic = struct.unpack_from("<HH", data, offset + 22)
    require(magic == 0x20B and bool(flags & 0x2000) == dll, "桌面程序类型不符")


def modules(value):
    if isinstance(value, list):
        for item in value:
            yield from modules(item)
    elif isinstance(value, dict):
        if "module" in value:
            key = value["module"]
            require(isinstance(key, str) and re.fullmatch("[a-f0-9]{64}", key), "模块摘要无效")
            yield key
        for item in value.values():
            yield from modules(item)


def expected_files(payload):
    expected = {DLL, GRANT, NOTICES, *PLANS}
    require(expected <= payload.keys(), "缺少基础管线、渲染库或许可文件")
    pe64(payload[DLL], dll=True)
    for path, (layers, diagnostics) in PLAN_LAYOUT.items():
        # 宿主通过 plans.hpp 固定同次构建的四份计划摘要。
        require(digest(payload[path]).encode("ascii") in payload[DLL], f"计划与渲染库不匹配 {path}")
        doc = read_json(payload[path])
        require(doc.get("format") == "studio-renderer" and doc.get("version") == 2,
                f"不兼容的渲染计划 {path}")
        displays = [r.get("layers") for r in doc.get("resources", [])
                    if r.get("name") == "display" and r.get("semantic") == "display"]
        require(displays == [layers] and bool(doc.get("diagnostics")) == diagnostics,
                f"计划视图或诊断模式不符 {path}")
        steps = doc.get("steps")
        require(isinstance(steps, list) and steps and
                all(step.get("op") in ("compute", "graphics") and "extension" not in step
                    for step in steps), f"基础包不接收外部 Pass {path}")
        keys = set(modules(doc))
        require(keys, f"空管线 {path}")
        for key in keys:
            name = f"native/.studio/renderer/{key}.spv"
            require(name in payload and digest(payload[name]) == key,
                    f"着色器缺失或摘要不符 {name}")
            expected.add(name)
    return expected


def validate(payload, client, identity, notices):
    """实际清单必须恰好匹配四份基础图的闭包，不能仅信任归档自报的文件表。

    client 为 None 时核对尚未配对客户端的中间组件，回执里不能有客户端摘要。
    """
    require(BUILD in payload, "缺少构建回执")
    receipt = read_json(payload[BUILD])
    for field, value in identity.items():
        require(receipt.get(field) == value, f"构建信息不符 {field}")
    if client is not None:
        pe64(client, dll=False)
        require(identity["stamp"].encode("ascii") in client, "客户端未嵌入本次构建标记")
    expected = expected_files(payload)
    require(set(payload) == expected | {BUILD}, "组件含多余文件")
    table = {name: digest(payload[name]) for name in expected}
    if client is not None:
        table[EXE] = digest(client)
    require(table == receipt.get("sha256"), "组件或客户端摘要不符")
    require(all(payload.get(path) == data for path, data in notices.items()), "授权或署名不符")
    return receipt


def bind(payload, client, identity, notices):
    """核对中间组件后，把本次客户端的摘要记进回执。"""
    receipt = validate(payload, None, identity, notices)
    receipt["sha256"][EXE] = digest(client)
    payload[BUILD] = (json.dumps(receipt, indent=2) + "\n").encode()


def read_archive(path, *, final=False):
    """最终包只复核相关条目。中间包不允许出现无关目录、额外文件或同名覆盖。"""
    with zipfile.ZipFile(path) as archive:
        files = {}
        prefix = ""
        if final:
            clients = [f.filename for f in archive.infolist()
                       if PurePosixPath(f.filename).name.casefold() == EXE]
            require(len(clients) == 1, "归档应只含一个桌面客户端")
            prefix = clients[0][:-len(EXE)]
            require(re.fullmatch("[^/]+/", prefix), "客户端必须位于单层成品目录")
        total = 0
        seen = set()
        for info in archive.infolist():
            name = info.filename
            require(info.orig_filename == name and name.startswith(prefix) and "\\" not in name and
                    all(v not in ("", ".", "..") and ":" not in v and v == v.rstrip(" .")
                        for v in name.rstrip("/").split("/")), f"归档路径异常 {name}")
            name = name[len(prefix):]
            if info.is_dir():
                require(final, "组件归档不应包含目录项")
                continue
            key = name.casefold()
            require(key not in seen, f"重复文件 {name}")
            seen.add(key)
            if final and not (key.startswith(("native/", "licenses/renderer/")) or
                              key in (EXE, INDEX, "build.txt")):
                require(PurePosixPath(key).name not in ("mw_native.dll", "mw_sky_sample.dll", "mw-native.zip"),
                        "渲染库位置错误或混入样例、中间包")
                continue
            total += info.file_size
            limit = 512 * MIB if final and key == EXE else 64 * MIB
            require(info.file_size <= limit and total <= (768 if final else 256) * MIB,
                    "组件文件过大")
            files[name] = archive.read(info)
        return files
