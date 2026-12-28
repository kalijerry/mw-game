"""旧写法的登记表改到一行一个的新写法。由 merge_generated.py 在解冲突时调用。

涉及 `tools/wiring_rules.py` 里宿主的依赖集合（现在在 `tools/host_deps/`）和
`crates/mw-packs/Cargo.toml` 的特性清单。做法：把分支和它的旧基线都改成新写法，再三方合并。
"""

import json
import re
import subprocess
import tempfile
import tomllib
from pathlib import Path

from pack_whole_machines import topic_names

WIRING_RULES = "tools/wiring_rules.py"
PACKS_MANIFEST = "crates/mw-packs/Cargo.toml"
HOST_DIR = "tools/host_deps/"
HOSTS = ("mw-headless", "mw-packs", "mw-factory-host", "mw-play", "mw-network")

LOADER = '''from pathlib import Path

HOST_DEPS = Path(__file__).resolve().parent / "host_deps"


def host(name):
    """宿主的直接依赖：`host_deps/<包名>.txt` 一行一个、按名排序，另加任何接线模块（mw-mod-*）。"""
    return set((HOST_DEPS / f"{name}.txt").read_text(encoding="utf-8").split()) | set(MODS)


'''
NOTE = "# 清单一行一个、按名排序：新项插在自己的位置上，几条线同时加才不会撞在同一行。\n"


def split_hosts(text):
    """旧写法的登记表拆成 (新写法的表, {宿主: 不含接线模块的依赖})。已是新写法的原样返回。"""
    if "HOST_DEPS" in text:
        return text, {}
    lists, hosts = {}, []
    for name in HOSTS:
        match = re.search(rf'^    "{name}": \("([\w/-]+)", \{{(.*?)\n    \}}\),\n', text, re.M | re.S)
        if match is None:
            continue
        lists[name] = {d for d in re.findall(r'"([^"]+)"', match[2]) if not d.startswith("mw-mod-")}
        hosts.append(f'    "{name}": ("{match[1]}", host("{name}")),\n')
        text = text[:match.start()] + text[match.end():]
    text = text.replace("WIRING = {", LOADER + "WIRING = {", 1).rstrip()
    text += ('\n\nMODS = [name for name in WIRING if name.startswith("mw-mod-")]\n'
             "# 宿主放在最后：它们要引用上面登记的全部接线模块。\nWIRING.update({\n" + "".join(hosts) + "})\n")
    return text, lists


def one_per_line(text):
    """特性清单里四项以上的数组改成一行一个、按名排序。"""
    start = text.find("[features]\n")
    if start < 0:
        return text
    end = text.find("\n[", start + 1)
    end = len(text) if end < 0 else end + 1

    def multi(match):
        items = sorted(set(re.findall(r'"([^"]+)"', match[2])))
        if len(items) < 4:
            return match[0]
        return f"{match[1]} = [\n" + "".join(f'    "{x}",\n' for x in items) + "]"

    section = re.sub(r"^([\w-]+) = \[([^\]]*)\]", multi, text[start:end], flags=re.M)
    if NOTE not in section:
        section = section.replace("[features]\n", "[features]\n" + NOTE, 1)
    return text[:start] + section + text[end:]


def _array(feature, items):
    if len(items) >= 4:
        return f"{feature} = [\n" + "".join(f'    "{x}",\n' for x in items) + "]"
    return f"{feature} = [" + ", ".join(f'"{x}"' for x in items) + "]"


def unify_features(base, ours, theirs):
    """三份清单里都有的特性按集合合好并写进三份，剩下的差别交给 git merge-file。"""
    texts = [one_per_line(t) for t in (base, ours, theirs)]
    tables = [tomllib.loads(t).get("features", {}) for t in texts]
    for feature in set(tables[0]) & set(tables[1]) & set(tables[2]):
        b, o, t = (set(table[feature]) for table in tables)
        block = _array(feature, sorted((t | (o - b)) - (b - o)))
        texts = [re.sub(rf"^{re.escape(feature)} = \[[^\]]*\]", lambda _: block, x, flags=re.M) for x in texts]
    return texts


def merge_names(base, ours, theirs):
    """三方合并一行一个的名单：两边的增删都算数，结果排序。"""
    b, o, t = (set(x.split()) for x in (base, ours, theirs))
    return "".join(f"{x}\n" for x in sorted((t | (o - b)) - (b - o)))


def three_way(base, ours, theirs):
    """git merge-file；合不干净返回 None。"""
    with tempfile.TemporaryDirectory() as tmp:
        paths = []
        for name, text in (("ours", ours), ("base", base), ("theirs", theirs)):
            path = Path(tmp) / name
            path.write_text(text, encoding="utf-8", newline="\n")
            paths.append(str(path))
        done = subprocess.run(["git", "merge-file", "-p", *paths], capture_output=True)
    return done.stdout.decode("utf-8") if done.returncode == 0 else None


# 只是往里添行的清单：两边各加各的就都留下（主干在前）。
CONTENT_LIB = "crates/mw-content/src/lib.rs"
ADD_ONLY = (
    CONTENT_LIB,
    "crates/mw-content/src/shard_items/groups.rs",
    "crates/mw-factory-host/src/hall_print/list.rs",
    "crates/mw-factory-host/src/plants/list.rs",
    "crates/mw-factory-host/src/plants/mod.rs",
    "tools/crate_rules.py",
)
CONFLICT = re.compile(r"^<{7} [^\n]*\n(.*?)^\|{7} [^\n]*\n(.*?)^={7}\n(.*?)^>{7} [^\n]*\n", re.M | re.S)


def balanced(text):
    return all(text.count(a) == text.count(b) for a, b in ("()", "[]", "{}"))


def add_both(base, ours, theirs):
    """冲突处两边都只是在同一位置添了完整的行才合，否则返回 None。"""
    with tempfile.TemporaryDirectory() as tmp:
        paths = []
        for name, text in (("ours", ours), ("base", base), ("theirs", theirs)):
            path = Path(tmp) / name
            path.write_text(text, encoding="utf-8", newline="\n")
            paths.append(str(path))
        done = subprocess.run(["git", "merge-file", "-p", "--diff3", *paths], capture_output=True)
    merged = done.stdout.decode("utf-8")
    hunks = CONFLICT.findall(merged)
    if done.returncode != len(hunks) or any(b or not balanced(o) or not balanced(t) for o, b, t in hunks):
        return None
    return CONFLICT.sub(lambda m: m[3] + m[1], merged)


PACKS_LIB = "crates/mw-packs/src/lib.rs"
STATE_SAVE = "crates/mw-factory-host/src/state_save.rs"
SITE_PAGES = re.compile(r"(?:^#\[rustfmt::skip\][^\n]*\n)?^pub use site_page::\{([^}]*)\};\n", re.M)
SKIP = "#[rustfmt::skip] // 一行一个、按名排序：几条线同时加页面才不会撞在同一行。\n"


def _page_key(text, match):
    """一段再导出靠它上面那行 cfg 认；没有 cfg 的记作空串。"""
    above = text[: match.start()].rstrip("\n").rsplit("\n", 1)[-1]
    return above if above.startswith("#[cfg") else ""


def _names(match):
    return {x.strip() for x in match[1].split(",") if x.strip()}


def _page_table(text):
    """{cfg 行: 名字}。同一个 cfg 下有两段的认不准，不放进来。"""
    found = [(_page_key(text, m), _names(m)) for m in SITE_PAGES.finditer(text)]
    keys = [key for key, _ in found]
    return {key: names for key, names in found if keys.count(key) == 1}


def unify_pages(base, ours, theirs):
    """三份里同一个 cfg 下的页面再导出按集合合好，写成一行一个。"""
    texts = (base, ours, theirs)
    tables = [_page_table(t) for t in texts]
    merged = {}
    for key in set(tables[0]) & set(tables[1]) & set(tables[2]):
        b, o, t = (table[key] for table in tables)
        merged[key] = sorted((t | (o - b)) - (b - o))

    def rewrite(text):
        def block(match):
            names = merged.get(_page_key(text, match))
            if names is None or len(names) < 3:
                return match[0]
            return SKIP + "pub use site_page::{\n" + "".join(f"    {n},\n" for n in names) + "};\n"

        return SITE_PAGES.sub(block, text)

    return [rewrite(t) for t in texts]


def glob_domains(text):
    return re.sub(r"^use crate::domains::\{[^}]*\};\n", "use crate::domains::*;\n", text, flags=re.M)


BLOCK_TABLE = "assets/packs/default/blocks.json"
ICON_TABLE = "assets/packs/default/models/icons.json"
HANDLED = (WIRING_RULES, PACKS_MANIFEST, PACKS_LIB, STATE_SAVE, BLOCK_TABLE, ICON_TABLE, *ADD_ONLY)


def merge_entries(base, ours, theirs):
    """按键三方合并一张 {键: 条目}；两边把同一个键改得不一样时返回 None。结果按键排序。"""
    out = {}
    for key in sorted({*base, *ours, *theirs}):
        b, o, t = base.get(key), ours.get(key), theirs.get(key)
        if o != b and t != b and o != t:
            return None
        value = t if o == b else o
        if value is not None:
            out[key] = value
    return out


def merge_table(path, base, ours, theirs):
    """默认材质包的方块表和图标表：两边的新条目排序后挨在一起时，git 合不了，按键合就行。"""
    name = "blocks" if path == BLOCK_TABLE else "icons"
    docs = [json.loads(text) for text in (base, ours, theirs)]
    tables = [d[name] if name == "blocks" else {i["key"]: i for i in d[name]} for d in docs]
    rest = [{k: v for k, v in d.items() if k != name} for d in docs]
    merged, other = merge_entries(*tables), merge_entries(*rest)
    if merged is None or other is None:
        return None
    result = {k: merged if k == name else other[k] for k in docs[2]}
    if name == "icons":
        result[name] = list(merged.values())
    return json.dumps(result, indent=2) + "\n"


def resolve(path, base, ours, theirs):
    """解一个登记表冲突。返回 {文件: 新内容或 (要加的名字, 要删的名字)}，解不了返回 None。"""
    if path in (BLOCK_TABLE, ICON_TABLE):
        merged = merge_table(path, base, ours, theirs)
        return None if merged is None else {path: merged}
    if path in ADD_ONLY:
        merged = add_both(base, ours, theirs)
        if path == CONTENT_LIB and merged is not None and "whole_machine_topics!" in merged:
            # 只能接在主干主题后。旧双登记分支、重复主题或重排留给人工核对。
            try:
                old, mine, main, result = map(topic_names, (base, ours, theirs, merged))
            except ValueError:
                return None
            n = len(old)
            if mine[:n] != old or main[:n] != old or result != main + mine[n:]:
                return None
        return None if merged is None else {path: merged}
    if path in (PACKS_LIB, STATE_SAVE):
        sides = unify_pages(base, ours, theirs) if path == PACKS_LIB else map(glob_domains, (base, ours, theirs))
        merged = three_way(*sides)
        return None if merged is None else {path: merged}
    if path == PACKS_MANIFEST:
        merged = three_way(*unify_features(base, ours, theirs))
        return None if merged is None else {path: merged}
    if path == WIRING_RULES:
        (old, before), (new, after) = split_hosts(base), split_hosts(ours)
        merged = three_way(old, new, theirs)
        if merged is None:
            return None
        out = {path: merged}
        for name in after:
            added, removed = after[name] - before.get(name, set()), before.get(name, set()) - after[name]
            if added or removed:
                out[HOST_DIR + name + ".txt"] = (added, removed)
        return out
    return None
