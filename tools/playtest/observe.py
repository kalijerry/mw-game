"""紧凑增量观测、UI 树 diff、按需截图配额与模型思考间隔归因。"""

from __future__ import annotations

from dataclasses import dataclass, field
import copy
import json
import time
from typing import Any, Sequence

if __package__:
    from .schema import (
        DEFAULT_MAX_OBS_BYTES,
        DEFAULT_MAX_SHOT_EDGE,
        RunLimits,
        is_int,
        safe_rel_path,
    )
else:
    from schema import (
        DEFAULT_MAX_OBS_BYTES,
        DEFAULT_MAX_SHOT_EDGE,
        RunLimits,
        is_int,
        safe_rel_path,
    )


def flatten_ui(nodes: Sequence[dict[str, Any]]) -> dict[str, dict[str, Any]]:
    """展平 UI 语义树以便按节点 id 计算增量 diff。"""
    flat: dict[str, dict[str, Any]] = {}
    for node in nodes:
        node_id = node.get("id")
        if isinstance(node_id, str):
            flat[node_id] = {k: v for k, v in node.items() if k != "children"}
        children = node.get("children")
        if isinstance(children, list):
            flat.update(flatten_ui(children))
    return flat


def diff_ui_tree(
    prev_nodes: Sequence[dict[str, Any]],
    curr_nodes: Sequence[dict[str, Any]],
) -> dict[str, Any]:
    """返回相对上一回合的 UI 节点增删改差异。"""
    prev = flatten_ui(prev_nodes)
    curr = flatten_ui(curr_nodes)
    added = [curr[k] for k in curr if k not in prev]
    removed = [k for k in prev if k not in curr]
    changed = [
        {"id": k, "delta": {field: val for field, val in node.items() if prev[k].get(field) != val}}
        for k, node in curr.items()
        if k in prev and prev[k] != node
    ]
    return {"added": added, "removed": removed, "changed": changed}


def _encode_bytes(payload: dict[str, Any]) -> int:
    return len(json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode("utf-8"))


def build_compact_observation(
    *,
    prev_ui: Sequence[dict[str, Any]],
    curr_ui: Sequence[dict[str, Any]],
    ego: dict[str, Any],
    audio_cues: Sequence[dict[str, Any]],
    last_audio_seq: int,
    max_obs_bytes: int = DEFAULT_MAX_OBS_BYTES,
    max_shot_edge: int = DEFAULT_MAX_SHOT_EDGE,
    screenshot_ref: str | None = None,
) -> tuple[dict[str, Any], int, bool]:
    """构建紧凑增量观测并在超限时按优先级截断，确保字节数不越界。"""
    if max_obs_bytes < 64:
        raise ValueError("max_obs_bytes 至少需要 64 字节")
    cues = [c for c in audio_cues if is_int(c.get("seq")) and c["seq"] > last_audio_seq]
    new_seq = max((c["seq"] for c in cues), default=last_audio_seq)
    payload: dict[str, Any] = {
        "ego": ego,
        "ui_diff": diff_ui_tree(prev_ui, curr_ui),
        "audio_cues": cues,
        "max_shot_edge": max_shot_edge,
        "truncated": False,
    }
    if screenshot_ref is not None:
        payload["screenshot_ref"] = safe_rel_path(screenshot_ref)
    if _encode_bytes(payload) <= max_obs_bytes:
        return payload, new_seq, False
    payload["truncated"] = True
    while payload["audio_cues"] and _encode_bytes(payload) > max_obs_bytes:
        payload["audio_cues"].pop(0)
    for bucket in ("added", "changed", "removed"):
        items = payload["ui_diff"][bucket]
        while items and _encode_bytes(payload) > max_obs_bytes:
            items.pop()
    if _encode_bytes(payload) > max_obs_bytes:
        payload = {"truncated": True, "sim_tick": ego.get("sim_tick", 0), "max_shot_edge": max_shot_edge}
    if _encode_bytes(payload) > max_obs_bytes:
        payload = {"truncated": True}
    return payload, new_seq, True


def attribute_gap(
    gap_start_ms: int,
    gap_end_ms: int,
    think_intervals: Sequence[dict[str, Any]],
) -> str:
    """判断卡顿或延迟区间是否与模型思考等待重叠。"""
    for item in think_intervals:
        if max(gap_start_ms, item["start_ms"]) < min(gap_end_ms, item["end_ms"]):
            return "model_think"
    return "game_or_host"


@dataclass
class ObservationTracker:
    """跟踪增量观测游标、按需截图配额与 realtime 思考间隔。"""

    limits: RunLimits
    clock_mode: str = "realtime"
    prev_ui: list[dict[str, Any]] = field(default_factory=list)
    last_audio_seq: int = 0
    steps_taken: int = 0
    screenshots_taken: int = 0
    burst_refs: list[str] = field(default_factory=list)
    think_intervals: list[dict[str, Any]] = field(default_factory=list)
    _active_think_start_ms: int | None = None

    def next_observation(
        self,
        *,
        curr_ui: Sequence[dict[str, Any]],
        ego: dict[str, Any],
        audio_cues: Sequence[dict[str, Any]] = (),
        screenshot_ref: str | None = None,
    ) -> dict[str, Any]:
        """推进一回合增量观测并返回紧凑 JSON 对象。"""
        obs, new_seq, _ = build_compact_observation(
            prev_ui=self.prev_ui, curr_ui=curr_ui, ego=ego,
            audio_cues=audio_cues, last_audio_seq=self.last_audio_seq,
            max_obs_bytes=self.limits.max_obs_bytes,
            max_shot_edge=self.limits.max_shot_edge,
            screenshot_ref=screenshot_ref,
        )
        self.prev_ui = copy.deepcopy(list(curr_ui))
        self.last_audio_seq = new_seq
        self.steps_taken += 1
        return obs

    def should_capture(self, *, on_demand: bool = False, anomaly_burst: bool = False) -> bool:
        """按需截图策略：绝不逐回合强制贴图，且严格遵守上限。"""
        return (on_demand or anomaly_burst) and self.screenshots_taken < self.limits.max_screenshots

    def register_screenshot(self, rel_path: str, *, burst: bool = False) -> str:
        """登记已落盘的截图相对路径并扣减预算。"""
        if self.screenshots_taken >= self.limits.max_screenshots:
            raise RuntimeError("截图数量已达上限 max_screenshots")
        safe = safe_rel_path(rel_path)
        self.screenshots_taken += 1
        if burst:
            self.burst_refs.append(safe)
        return safe

    def start_think(self, ts_ms: int | None = None) -> int:
        """记录一次模型推理开始时间戳（毫秒）。"""
        now = time.monotonic_ns() // 1_000_000 if ts_ms is None else ts_ms
        self._active_think_start_ms = now
        return now

    def end_think(self, ts_ms: int | None = None) -> dict[str, Any]:
        """结束一次模型推理计时，并写入归因标签。"""
        if self._active_think_start_ms is None:
            raise RuntimeError("未调用 start_think，无法结束思考计时")
        end = time.monotonic_ns() // 1_000_000 if ts_ms is None else ts_ms
        start = self._active_think_start_ms
        self._active_think_start_ms = None
        record = {
            "step": self.steps_taken,
            "start_ms": start,
            "end_ms": max(end, start),
            "duration_ms": max(0, end - start),
            "clock_mode": self.clock_mode,
            "attribution": "model_think",
        }
        self.think_intervals.append(record)
        return record
