"""tools/playtest 单元测试：剧本校验、预算拦截、增量观测、思考归因、去重、脱敏与禁发单。"""

import ast
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

TOOLS_DIR = Path(__file__).resolve().parent
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

from check_names import RULES, matches, read_rules  # noqa: E402
from playtest import report as pt_report  # noqa: E402
from playtest import runner as pt_runner  # noqa: E402

MISSIONS_DIR = TOOLS_DIR / "playtest" / "missions"
PERSONAS_DIR = TOOLS_DIR / "playtest" / "personas"


class FakeProc:
    """模拟子进程生命周期，验证编排器独占管理与超时强杀。"""

    def __init__(self, cmd, events, timeout_once=False):
        self.cmd = cmd
        self.events = events
        self.timeout_once = timeout_once
        self.killed = False

    def terminate(self):
        self.events.append(("terminate", self.cmd[0], next((a for a in self.cmd if "role=" in a), "")))

    def wait(self, timeout=None):
        if self.timeout_once:
            self.timeout_once = False
            raise subprocess.TimeoutExpired(self.cmd, timeout or 0)
        self.events.append(("wait", self.cmd[0]))
        return 0

    def kill(self):
        self.killed = True
        self.events.append(("kill", self.cmd[0]))


class PlaytestPipelineTests(unittest.TestCase):
    def test_all_missions_and_personas_validate(self):
        mission_files = sorted(MISSIONS_DIR.glob("*.json"))
        persona_files = sorted(PERSONAS_DIR.glob("*.json"))
        self.assertGreaterEqual(len(mission_files), 6)
        self.assertEqual(len(persona_files), 4)
        missions = {m["id"]: m for m in (pt_runner.load_mission(p) for p in mission_files)}
        personas = {p["id"]: p for p in (pt_runner.load_persona(f) for f in persona_files)}
        self.assertEqual(set(personas), {"novice", "builder", "explorer", "a11y_focused"})
        self.assertEqual(pt_runner.effective_clock_mode(missions["onboarding"]), "think_pause")
        self.assertEqual(
            pt_runner.effective_clock_mode(missions["multiplayer_sync_reconnect"], "think-pause"),
            "realtime",
        )
        self.assertEqual(
            pt_runner.effective_clock_mode(missions["vehicle_and_combat"], "think_pause"),
            "realtime",
        )

    def test_invalid_mission_and_persona_rejected(self):
        with self.assertRaises(ValueError):
            pt_runner.validate_mission({"id": "x", "title": "t"})
        with self.assertRaises(ValueError):
            pt_runner.validate_mission({"id": "x", "title": "t", "goal": "g", "profile": "cheat"})
        with self.assertRaises(ValueError):
            pt_runner.validate_mission({"id": "x", "title": "t", "goal": "g", "clock_mode": "warp"})
        with self.assertRaises(ValueError):
            pt_runner.validate_mission({
                "id": "x", "title": "t", "goal": "g",
                "budget": {"max_steps": 0},
            })
        for flags, needle in (
            ({"multiplayer": True}, "multiplayer=true"),
            ({"perf_sensitive": True}, "perf_sensitive=true"),
            ({"multiplayer": True, "perf_sensitive": True}, "multiplayer=true"),
        ):
            for mode in ("think_pause", "think-pause"):
                with self.assertRaises(ValueError) as ctx:
                    pt_runner.validate_mission({
                        "id": "x", "title": "t", "goal": "g",
                        "clock_mode": mode, **flags,
                    })
                self.assertIn(needle, str(ctx.exception))
                self.assertIn("think_pause", str(ctx.exception))
        with self.assertRaises(ValueError):
            pt_runner.validate_persona({"id": "p", "name": "n", "experience_level": "novice", "play_style": "s", "extra": 1})

    def test_budget_limits_and_screenshot_caps(self):
        limits = pt_runner.RunLimits(
            max_steps=5, max_screenshots=2, max_elapsed_secs=30.0,
            max_obs_bytes=1024, max_input_tokens=100, max_output_tokens=50,
        )
        self.assertIsNone(pt_runner.check_budget(limits, steps=4, screenshots=1, elapsed_secs=29.9, input_tokens=99, output_tokens=49))
        self.assertEqual(pt_runner.check_budget(limits, steps=5), "max_steps")
        self.assertEqual(pt_runner.check_budget(limits, screenshots=2), "max_screenshots")
        self.assertEqual(pt_runner.check_budget(limits, elapsed_secs=30.0), "max_elapsed_secs")
        self.assertEqual(pt_runner.check_budget(limits, input_tokens=100), "max_input_tokens")
        self.assertEqual(pt_runner.check_budget(limits, output_tokens=50), "max_output_tokens")

        tracker = pt_runner.ObservationTracker(limits=limits)
        self.assertFalse(tracker.should_capture())
        self.assertTrue(tracker.should_capture(on_demand=True))
        tracker.register_screenshot("frames/0001.png")
        tracker.register_screenshot("frames/burst_0002.png", burst=True)
        self.assertEqual(tracker.burst_refs, ["frames/burst_0002.png"])
        self.assertFalse(tracker.should_capture(anomaly_burst=True))
        with self.assertRaises(RuntimeError):
            tracker.register_screenshot("frames/0003.png")
        with self.assertRaises(ValueError):
            pt_runner.ObservationTracker(limits=limits).register_screenshot("/abs/shot.png")

    def test_incremental_observation_and_byte_truncation(self):
        limits = pt_runner.RunLimits(max_obs_bytes=220, max_shot_edge=960)
        tracker = pt_runner.ObservationTracker(limits=limits, clock_mode="realtime")
        ui1 = [{"id": "win", "role": "window", "label": "Title", "children": [{"id": "btn.start", "role": "button", "label": "开始"}]}]
        obs1 = tracker.next_observation(
            curr_ui=ui1, ego={"sim_tick": 10},
            audio_cues=[{"seq": 1, "cue_id": "ui.hover"}, {"seq": 2, "cue_id": "ui.click"}],
        )
        encoded1 = json.dumps(obs1, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
        self.assertLessEqual(len(encoded1), 220)
        self.assertNotIn("screenshot_ref", obs1)

        ui2 = [{"id": "win", "role": "window", "label": "Title", "children": [
            {"id": "btn.start", "role": "button", "label": "开始游戏中" + "长" * 120},
            {"id": "lbl.extra", "role": "label", "label": "附加文本" * 40},
        ]}]
        obs2 = tracker.next_observation(
            curr_ui=ui2, ego={"sim_tick": 20},
            audio_cues=[{"seq": 2, "cue_id": "ui.click"}, {"seq": 3, "cue_id": "sfx.step"}],
        )
        encoded2 = json.dumps(obs2, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
        self.assertTrue(obs2["truncated"])
        self.assertLessEqual(len(encoded2), 220)

        diff = pt_runner.diff_ui_tree(ui1, [{"id": "win", "role": "window", "label": "Title", "children": [{"id": "btn.start", "role": "button", "label": "继续"}, {"id": "btn.quit", "role": "button", "label": "退出"}]}])
        self.assertEqual([n["id"] for n in diff["added"]], ["btn.quit"])
        self.assertEqual(diff["removed"], [])
        self.assertEqual(diff["changed"], [{"id": "btn.start", "delta": {"label": "继续"}}])

    def test_audio_cue_cursor_and_think_interval_attribution(self):
        tracker = pt_runner.ObservationTracker(limits=pt_runner.RunLimits(), clock_mode="realtime")
        obs1 = tracker.next_observation(curr_ui=[], ego={"sim_tick": 1}, audio_cues=[{"seq": 1}, {"seq": 3}])
        self.assertEqual([c["seq"] for c in obs1["audio_cues"]], [1, 3])
        obs2 = tracker.next_observation(curr_ui=[], ego={"sim_tick": 2}, audio_cues=[{"seq": 2}, {"seq": 3}, {"seq": 4}])
        self.assertEqual([c["seq"] for c in obs2["audio_cues"]], [4])
        mut_ui = [{"id": "panel", "role": "panel", "label": "A", "children": [{"id": "lbl", "role": "label", "label": "旧"}]}]
        tracker.next_observation(curr_ui=mut_ui, ego={"sim_tick": 3})
        mut_ui[0]["children"][0]["label"] = "新"
        obs3 = tracker.next_observation(curr_ui=mut_ui, ego={"sim_tick": 4})
        self.assertEqual(obs3["ui_diff"]["changed"], [{"id": "lbl", "delta": {"label": "新"}}])

        tracker.start_think(1000)
        rec = tracker.end_think(1450)
        self.assertEqual(rec["duration_ms"], 450)
        self.assertEqual(rec["attribution"], "model_think")
        self.assertEqual(pt_runner.attribute_gap(1200, 1500, tracker.think_intervals), "model_think")
        self.assertEqual(pt_runner.attribute_gap(1500, 1900, tracker.think_intervals), "game_or_host")

    def test_orchestrator_splits_roles_and_cleans_up_exclusively(self):
        mission = pt_runner.load_mission(MISSIONS_DIR / "05_multiplayer_sync_reconnect.json")
        events = []
        spawned = []

        def fake_popen(cmd):
            spawned.append(cmd)
            return FakeProc(cmd, events, timeout_once=(cmd[0] == "game"))

        with pt_runner.PlaytestOrchestrator(
            game_bin="game", mcp_bin="mcp", mission=mission, port=9123,
            clock_mode="think-pause", popen=fake_popen,
        ) as orch:
            self.assertEqual(orch.clock_mode, "realtime")
            self.assertIn("--mcp-role=player", spawned[1])
            self.assertIn("--mcp-role=oracle", spawned[2])
            self.assertIn("--clock-mode=realtime", spawned[0])
            self.assertIn("--playtest-profile=authentic", spawned[0])

        term_order = [e[2] or e[1] for e in events if e[0] == "terminate"]
        self.assertEqual(term_order, ["--mcp-role=oracle", "--mcp-role=player", "game"])
        self.assertIn(("kill", "game"), events)
        with self.assertRaises(ValueError):
            pt_runner.build_mcp_command("mcp", "dev", port=9123, max_shot_edge=1280)

    def test_report_dedup_redaction_and_cross_language_fingerprint(self):
        fp1 = pt_report.dedup_fingerprint("ux", "Button  Unreachable", "Inventory.Save")
        fp2 = pt_report.dedup_fingerprint("ux", "  button unreachable  ", "inventory.save")
        fp3 = pt_report.dedup_fingerprint("bug", "button unreachable", "inventory.save")
        self.assertEqual(fp1, fp2)
        self.assertNotEqual(fp1, fp3)
        self.assertTrue(fp1.startswith("pt-") and len(fp1) == 19)

        secret = "super-secret-value-123"
        report = pt_report.build_feedback_report(
            mission_id="onboarding", persona_id="novice", profile="authentic",
            clock_mode="think_pause", completed=True,
            summary=f"日志路径 /Users/alice/mw.log 令牌 MW_PROBE_TOKEN={secret}",
            findings=[
                {
                    "category": "ux", "severity": "minor",
                    "title": "Button  Unreachable", "key_component": "Inventory.Save",
                    "summary": "首次出现 Bearer abc.def.ghi",
                    "repro_steps": ["打开 /home/bob/save 并点击保存"],
                    "evidence_refs": ["frames/0001.png"],
                    "location": [10_000_000_000, 64, -5],
                },
                {
                    "category": "ux", "severity": "major",
                    "title": "button unreachable", "key_component": "inventory.save",
                    "summary": "重复发现应被去重",
                },
            ],
            evidence_manifest="evidence/manifest.json",
            extra_secrets=(secret,),
        )
        self.assertEqual(len(report["findings"]), 1)
        self.assertIn("首次出现", report["findings"][0]["summary"])
        dumped = json.dumps(report, ensure_ascii=False)
        for leaked in ("/Users/alice", "/home/bob", secret, "abc.def.ghi"):
            self.assertNotIn(leaked, dumped)
        edge_cases = [
            ('{"probe_token":"xyz999"}', "xyz999"),
            ("Authorization: Basic dXNlcjpwYXNz", "dXNlcjpwYXNz"),
            ("MW_PROBE_TOKEN='quoted secret'", "quoted secret"),
            ('MW_PROBE_TOKEN="escaped \\"val\\" secret"', "val"),
            ('{"authorization": "Bearer hdr.tok.sig"}', "hdr.tok.sig"),
        ]
        for raw, secret_part in edge_cases:
            redacted = pt_report.sanitize_text(raw)
            self.assertNotIn(secret_part, redacted, f"未脱敏：{raw!r} -> {redacted!r}")
            self.assertIn("<REDACTED>", redacted)
        self.assertEqual(pt_report.sanitize_text('{"probe_token":"xyz999"}'), '{"probe_token":"<REDACTED>"}')
        with self.assertRaises(ValueError):
            pt_report.normalize_evidence_ref("/Users/alice/shot.png")
        with self.assertRaises(ValueError):
            pt_report.normalize_evidence_ref("../escape.png")

        with tempfile.TemporaryDirectory() as tmp:
            paths = pt_report.write_report_bundle(Path(tmp), report, parent_issue="#3638")
            draft = json.loads(paths["draft"].read_text(encoding="utf-8"))
            self.assertTrue(draft["draft_only"])
            self.assertFalse(draft["auto_submit"])
            self.assertTrue(draft["requires_maintainer_review"])
            self.assertIn("Refs #3638", draft["body"])

    def test_report_module_forbids_auto_issue_and_network_imports(self):
        tree = ast.parse((TOOLS_DIR / "playtest" / "report.py").read_text(encoding="utf-8"))
        forbidden = {"subprocess", "urllib", "http", "socket", "requests", "httpx"}
        imported = set()
        for node in ast.walk(tree):
            if isinstance(node, ast.Import):
                imported.update(alias.name.split(".")[0] for alias in node.names)
            elif isinstance(node, ast.ImportFrom) and node.module:
                imported.add(node.module.split(".")[0])
        self.assertFalse(imported & forbidden, f"report.py 不得导入联网/子进程模块：{imported & forbidden}")

    def test_missions_personas_and_sample_report_pass_naming_rules(self):
        rules = read_rules(RULES)
        for path in (*MISSIONS_DIR.glob("*.json"), *PERSONAS_DIR.glob("*.json")):
            text = path.read_text(encoding="utf-8")
            for idx, line in enumerate(text.splitlines(), 1):
                self.assertFalse(matches(line, rules), f"{path.name}:{idx} 命中命名规则")
        sample = pt_report.build_feedback_report(
            mission_id="onboarding", persona_id="novice", profile="authentic",
            clock_mode="think_pause", completed=True, summary="流程正常，按钮标签清晰。",
            findings=[{"category": "accessibility", "severity": "minor", "title": "焦点提示偏弱", "summary": "按钮获得焦点时边框对比度略低。", "evidence_refs": ["frames/0001.png"]}],
        )
        for text in (json.dumps(sample, ensure_ascii=False), pt_report.render_markdown(sample)):
            for idx, line in enumerate(text.splitlines(), 1):
                self.assertFalse(matches(line, rules), f"样例报告第 {idx} 行命中命名规则")


    def test_packs_trial_validation_and_agent_command(self):
        base = {"id": "x", "title": "t", "goal": "g"}
        self.assertIsNone(pt_runner.validate_mission(base)["packs"])
        self.assertFalse(pt_runner.validate_mission(base)["trial"])
        self.assertEqual(pt_runner.validate_mission({**base, "packs": " Sandbox "})["packs"], "sandbox")
        self.assertEqual(pt_runner.validate_mission({**base, "packs": "default", "trial": True})["trial"], True)
        for bad in ({"packs": ""}, {"packs": "   "}, {"packs": "other"}, {"packs": 1}, {"trial": "yes"}, {"trial": 1}):
            with self.assertRaises(ValueError):
                pt_runner.validate_mission({**base, **bad})
        self.assertEqual(pt_runner.build_agent_command("mw-agent", 9001, base), ["mw-agent", "--port", "9001"])
        full = pt_runner.validate_mission({**base, "packs": "sandbox", "trial": True})
        cmd = pt_runner.build_agent_command("mw-agent", 9002, full)
        self.assertEqual(cmd, ["mw-agent", "--port", "9002", "--packs", "sandbox", "--trial"])
        self.assertNotIn("--playtest", cmd)
        self.assertFalse(any(arg.startswith("--probe-port") for arg in cmd))


if __name__ == "__main__":
    unittest.main()
