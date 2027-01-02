"""在稳定游玩画面中，核对游戏量表、渲染器订阅与实际配置。结束时恢复原值。"""
import argparse
from pathlib import Path
import sys
import time


def check(source, pipe, probe, counters, expected_sample, lighting=False, fg=False):
    sys.path.insert(0, str(Path(source).resolve() / "tools"))
    sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/playtest"))
    from control import Client
    from smoke_harness import probe_ask

    def gauges():
        return probe_ask(Path(probe) / "endpoint.json", {"cmd": "counters"})["gauges"]

    with Client(pipe) as c:
        before = gauges()
        reply = c.request("status")
        time.sleep(.1)
        after = gauges()
        assert reply["result"] == "snapshot"
        epoch, status = reply["epoch"], reply["status"]
        sample, bus = status["sample"], status["bus"]
        assert status["desktop"] and status["gpu"]["totalMs"] > 0
        expected_draws = 12 if fg else 11 if lighting else 6
        assert status["gpu"]["draws"] == expected_draws, status["gpu"]
        assert not after["native.validation_issues"]
        if expected_sample is not None:
            assert after["native.sample_enabled"] == expected_sample
        if counters:
            assert status["gpu"]["readbackBytes"] >= (80 if lighting or fg else 16)
            assert after["native.gpu_world"] == after["native.world"]
            assert after["native.gpu_serial"] <= after["native.serial"]
            for eye in ("left", "right"):
                groups = after["native.gpu_" + eye + "_groups"]
                assert groups == after["native." + eye + "_tiles"]
                print(eye, "GPU groups", int(groups))
        assert bus["world"] == epoch-1 == before["native.world"] == after["native.world"] > 0
        assert (status["view"] == "pair") == (after["native.right_tiles"] > 0)
        for name, value in [
            ("native.serial", sample["presentation"]), ("native.frame", sample["frame"]),
            ("native.sequence", bus["publications"]),
        ]:
            assert before[name] <= value <= after[name], (name, before[name], value, after[name])
        assert sample["frame"] > 0 and status["gpu"]["frame"] <= sample["frame"]
        old = status["style"]
        new = "silver" if old == "warm" else "warm"
        print("view", status["view"], "world", epoch-1, "frame", sample["frame"],
              "gpu", status["gpu"]["frame"], "serial", sample["presentation"])
        command = c.message("style", style=new, epoch=epoch)
        c.write(command)
        result = c.read()
        assert result["result"] == "applied" and result["status"]["style"] == new
        try:
            c.write(command)
            assert c.read()["result"] == "duplicate"
            c.write(b'{"op":false}\n')
            assert c.read()["result"] == "invalid"
            stale = c.request("style", style=old, epoch=epoch+1)
            assert stale["result"] == "stale" and stale["status"]["style"] == new
            assert c.request("pause")["result"] == "disabled"
            assert c.request("subscribe", intervalMs=8)["result"] == "applied"
            pulse = c.read()
            assert pulse["id"] == 0 and pulse["result"] == "snapshot"
            assert pulse["status"]["style"] == new
            last = pulse["status"]["sample"]["frame"]
            # 让接收方向后积压，渲染线程必须继续推进。
            time.sleep(.45)
            assert gauges()["native.frame"] > last
            assert c.request("unsubscribe")["result"] == "applied"
        finally:
            restored = c.request("style", style=old, epoch=epoch)
            assert restored["status"]["style"] == old
        print("applied", new, "duplicate invalid stale disabled, restored", old)
    with Client(pipe) as c:
        assert c.request("status")["status"]["style"] == old


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("source")
    parser.add_argument("pipe")
    parser.add_argument("probe")
    parser.add_argument("--counters", action="store_true", help="启用分块计数时核对每眼派发")
    parser.add_argument("--sample", dest="expected_sample", type=int, choices=[0, 1], help="预期的样例启用状态")
    parser.add_argument("--lighting", action="store_true", help="高级图")
    parser.add_argument("--fg", action="store_true", help="高级图和插帧呈现")
    check(**vars(parser.parse_args()))
