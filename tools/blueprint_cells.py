"""长方体清单 ↔ 分组格子表。格式见 `crates/mw-world/src/boxlist.rs`，只用标准库。

清单里不是长方体的行（注释、镜头、设备位置等，由各读取方解释）原样留着：
第一条长方体内容之前的是开头，其余是结尾。"""
from box_list import encode


def _row(line):
    parts = line.split(" ")
    if len(parts) not in (6, 7) or (len(parts) == 7 and parts[6] != "m"):
        return None
    try:
        return [int(v) for v in parts[:6]], len(parts) == 7
    except ValueError:
        return None


def parse(text):
    """返回 `(开头行, {组名: {(x, y, z): 键}}, 结尾行)`，组按出现次序。"""
    head, tail, groups, group, key, body = [], [], {}, "", None, False
    for line in text.splitlines():
        found = _row(line)
        if line.startswith("> "):
            group, key, body = line[2:], None, True
            groups.setdefault(group, {})
        elif line.startswith("= "):
            key, body = line[2:], True
        elif found:
            (x0, y0, z0, x1, y1, z1), mirrored = found
            if key is None:
                raise ValueError(f"长方体前面没有 `= 键`：{line}")
            xs = set(range(x0, x1 + 1))
            if mirrored:
                xs |= {-x for x in xs}
            cells = groups.setdefault(group, {})
            for x in xs:
                for y in range(y0, y1 + 1):
                    for z in range(z0, z1 + 1):
                        cells[x, y, z] = key
        else:
            (tail if body else head).append(line)
    return head, groups, tail


def write(head, groups, tail):
    body = "".join(line + "\n" for line in head)
    # 没分组的格子必须写在第一个 `> 组名` 之前。
    for name in sorted(groups, key=bool):
        body += (f"> {name}\n" if name else "") + encode(groups[name])
    return body + "".join(line + "\n" for line in tail)


def same(a, b):
    """两份分组格子是不是逐格相同（空组不算）。"""
    return {n: c for n, c in a.items() if c} == {n: c for n, c in b.items() if c}
