"""超大工厂基准的汇总：三次取范围、写历史记录、和上一次比。只处理数据，不跑东西。"""

# 指标键、表头、单位换算（原值除以它）、判变慢的幅度。幅度按暂定值。
METRICS = [
    ("sim_ms.p50", "模拟每刻 P50 ms", 1, 0.15),
    ("sim_ms.p99", "模拟每刻 P99 ms", 1, 0.25),
    ("client_ms.p50", "画面线程逻辑 P50 ms", 1, 0.25),
    ("frame_cpu_ms", "每帧处理器 P50 ms", 1, 0.25),
    ("frame_total_ms", "整帧含显卡 P50 ms", 1, 0.20),
    ("heap_bytes", "内存 MB", 1 << 20, 0.10),
    ("save_ms", "存档 ms", 1, 0.25),
    ("autosave_stall_ms", "自动存档停顿 ms", 1, 0.25),
    ("load_ms", "读档 ms", 1, 0.25),
    ("save_bytes", "存档 MB", 1 << 20, 0.10),
    ("net_up_bps", "上行 KB/s", 1024, 0.15),
    ("net_down_bps", "下行 KB/s", 1024, 0.15),
]


def short(commit):
    """提交缩写；带本地改动的保留标记。"""
    return commit[:9] + commit[40:]


def pick(result, key):
    """按点分键取一次结果里的数；没量到为 None。"""
    for part in key.split("."):
        result = result.get(part) if isinstance(result, dict) else None
    return result


def ranges(results):
    """同一规模几次结果 → {指标: [最小, 最大]}。"""
    out = {}
    for key, _, _, _ in METRICS:
        values = [v for v in (pick(r, key) for r in results) if v is not None]
        if values:
            out[key] = [min(values), max(values)]
    return out


def show(span, scale):
    low, high = (f"{v / scale:.3g}" if v / scale < 1000 else f"{v / scale:.0f}" for v in span)
    return low if low == high else f"{low}–{high}"


def table(row):
    """一次记录的表：指标一行，规模一列。"""
    sizes = sorted(row["sizes"], key=int)
    out = [f"| 指标 | {' | '.join(f'{int(n):,} 台' for n in sizes)} |", "|---" * (len(sizes) + 1) + "|"]
    for key, title, scale, _ in METRICS:
        cells = [row["sizes"][n].get(key) for n in sizes]
        if any(cells):
            out.append(f"| {title} | {' | '.join(show(c, scale) if c else '—' for c in cells)} |")
    return "\n".join(out)


def regressions(old, new):
    """两次记录里变慢超过幅度的项。整段范围都越过上次最差值才算，单次抖动不报。"""
    found = []
    for size, now in new["sizes"].items():
        before = old["sizes"].get(size, {})
        for key, title, scale, limit in METRICS:
            if key in now and key in before and now[key][0] > before[key][1] * (1 + limit):
                found.append({"size": size, "key": key, "title": title,
                              "before": show(before[key], scale), "after": show(now[key], scale)})
    return found


def previous(history, row):
    """同一台机器上一次、且规模有交集的记录。"""
    same = [r for r in history if r["host"] == row["host"] and set(r["sizes"]) & set(row["sizes"])]
    return same[-1] if same else None


def document(history):
    """整份历史 → 说明页，新记录在前。"""
    out = ["# 超大工厂性能记录", "",
           "由 `tools/factory_bench.py --record` 生成，不要手改。量法和读法见 "
           "[说明](../guides/factory-bench.md)。范围是同一提交几次运行的最小值到最大值。"]
    for i in range(len(history) - 1, -1, -1):
        row = history[i]
        out += ["", f"## {row['date']} {short(row['commit'])}（{row['host']}，{row['runs']} 次）", "", *([row["note"], ""] if row.get("note") else []), table(row)]
        old = previous(history[:i], row)
        for r in regressions(old, row) if old else []:
            out += ["", f"- 变慢：{int(r['size']):,} 台的{r['title']} {r['before']} → {r['after']}"
                    f"（对比 {short(old['commit'])}）"]
    return "\n".join(out) + "\n"


def parse_frames(text):
    """从帧阶段基准的报告里取走动场景的数；软件光栅化时整帧时间没有意义，不取。"""
    section, out = "", {}
    software = "llvmpipe" in text or "SwiftShader" in text
    for line in text.splitlines():
        if line.startswith("## "):
            section = line[3:].strip()
        cells = [c.strip() for c in line.split("|")]
        if section != "walk-moving" or len(cells) < 4:
            continue
        if cells[1] == "全部":
            out["frame_cpu_ms"] = float(cells[2]) / 1000
        if cells[1] == "整帧含显卡" and not software:
            out["frame_total_ms"] = float(cells[2]) / 1000
    return out
