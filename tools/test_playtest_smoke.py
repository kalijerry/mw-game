"""真实玩家试玩全链路冒烟测试（tools/playtest/smoke.py）。"""

from pathlib import Path
import sys
import unittest

TOOLS_DIR = Path(__file__).resolve().parent
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

from playtest import smoke as pt_smoke  # noqa: E402


class PlaytestSmokeTests(unittest.TestCase):
    def setUp(self):
        self.mcp_bin = pt_smoke.find_binary("mw-mcp", "MW_MCP_BIN")
        self.agent_bin = pt_smoke.find_binary("mw-agent", "MW_AGENT_BIN")

    def test_authentic_matrix_and_player_isolation(self):
        if self.mcp_bin is None or self.agent_bin is None:
            self.skipTest("未构建 mw-mcp 或 mw-agent，跳过实机冒烟")
        res = pt_smoke.run_authentic_matrix(self.agent_bin, self.mcp_bin)
        self.assertTrue(res["ok"])
        self.assertEqual(res["denied_commands"], len(pt_smoke.AUTHENTIC_DENIED))
        self.assertTrue(res["creative_rejected"])

    def test_headless_loop_and_deterministic_replay(self):
        if self.agent_bin is None:
            self.skipTest("未构建 mw-agent，跳过无头闭环冒烟")
        res = pt_smoke.run_headless_loop_and_replay(self.agent_bin)
        self.assertTrue(res["ok"])
        self.assertGreaterEqual(res["steps"], 10)
        self.assertEqual(res["replay_lines"], res["steps"])

    def test_oracle_isolation_and_redaction(self):
        if self.mcp_bin is None:
            self.skipTest("未构建 mw-mcp，跳过角色隔离与预言机冒烟")
        res = pt_smoke.run_oracle_isolation_and_redaction(self.mcp_bin)
        self.assertTrue(res["ok"])
        self.assertEqual(res["oracle_events_captured"], 2)
        self.assertTrue(res["redaction_ok"])


if __name__ == "__main__":
    unittest.main()
