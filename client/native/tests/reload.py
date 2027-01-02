"""在同一宿主进程验证作者工作流。修改独立工程副本，不触碰源码和 DLL。"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

from harness import Bridge, scene

HERE = Path(__file__).resolve().parents[1]


def exercise(dll, pack):
    h = Bridge(dll)
    geometry = scene()
    stable = ([], *geometry[1:])

    def render():
        h.send(stable)
        pixels = h.pixels()
        assert not h.failures
        return pixels

    def command(*params, succeeds=True):
        with tempfile.TemporaryFile() as log:
            line = [sys.executable, "-B", HERE / "dev.py", "--native", dll.parent,
                    "--pack", pack, "--wait", "8", *params]
            with subprocess.Popen(line, stdout=log, stderr=subprocess.STDOUT) as process:
                end = time.monotonic() + 90
                while process.poll() is None:
                    if time.monotonic() >= end:
                        process.kill()
                        raise TimeoutError("作者工具没有结束")
                    h.send(stable, capture=False)
                    time.sleep(.012)
                log.seek(0)
                text = log.read().decode("utf8", errors="replace")
                assert (process.returncode == 0) == succeeds, text
                print(params, text.splitlines()[-1])
                return json.loads(text.splitlines()[-1]) if succeeds else text

    try:
        h.configure(497, 281, 1)
        h.send(geometry, capture=False)
        before = command("--status")
        inspection = pack / "probe.json"
        command("--inspect", inspection)
        record = json.loads(inspection.read_text(encoding="utf8"))["recording"]
        assert record["counters"] and "rayQuery" in [p["name"] for p in record["passes"]]
        assert before["query"] and before["quality"] >= 2
        assert before["sr"] == (os.environ.get("MW_NATIVE_SR") == "1")
        assert command("--tune", "--query", "0", "--debug", "4")["query"] is False
        assert not any(abs(c-128) > 4 for c in render()[:3])
        assert command("--tune", "--query", "1", "--debug", "0", "--quality", "4")["query"]
        use = command("--tune", "--look", "shafts=1.25", "--look", "cloudAmount=0")
        assert use["look"] == {"shafts": 1.25, "cloudAmount": 0}
        assert "replace_ms" not in use
        command("--tune", "--look", "badName=1", "--look", "shafts=2", succeeds=False)
        assert command("--status")["look"] == use["look"]
        assert command("--tune", "--look", "shafts=default")["look"] == {"cloudAmount": 0}
        edge = command("--tune", "--defaults", "--look", "nightShafts=0.5", "--look", "parallax=1")
        assert edge["look"] == {"nightShafts": .5, "parallax": 1}
        assert command("--tune", "--defaults")["look"] == {}
        original = render()
        shader = pack / "advanced/Present.slang"
        text = shader.read_text(encoding="utf8")
        marker = "    return float4(c,1.);"
        assert marker in text
        shader.write_text(text.replace(marker, "if (frame[48].x>=0.) return float4(1.,0.,1.,1.); "+marker), encoding="utf8")
        command("--auto")
        assert render()[:4] == bytes([255, 0, 255, 255]) and render() != original
        shader.write_text("invalid !!!\n" + text, encoding="utf8")
        issue = command("--auto", succeeds=False)
        assert "Present.slang" in issue
        assert render()[:4] == bytes([255, 0, 255, 255])
        shader.write_text(text, encoding="utf8")
        preset = pack / "advanced/quality.ts"
        saved = preset.read_text(encoding="utf8")
        preset.write_text(saved.replace("[4,", "[9,"), encoding="utf8")
        assert "budget" in command("--auto", succeeds=False)
        assert render()[:4] == bytes([255, 0, 255, 255])
        preset.write_text(saved, encoding="utf8")
        command("--auto")
        assert render()[:4] != bytes([255, 0, 255, 255])
        print("已验证变体切换、改色、编译错误、预算错误及恢复")
    finally:
        h.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("dll", type=Path)
    args = parser.parse_args()
    os.environ.update(MW_NATIVE_DEV="1", MW_NATIVE_PACK="advanced", MW_NATIVE_RAYQUERY="1",
                      MW_NATIVE_QUALITY="3", MW_NATIVE_HDR="0", PYTHONUTF8="1")
    with tempfile.TemporaryDirectory() as directory:
        path = shutil.copytree(HERE / "pack", Path(directory) / "author")
        exercise(args.dll.resolve(), path)
