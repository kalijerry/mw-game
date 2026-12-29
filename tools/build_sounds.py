"""生成默认资源包的程序化可爱风格音效（55 类、145 个变体）。

零外部录音依赖，仅需 Python 标准库与 numpy；相同输入跨平台输出完全一致。
爆炸声例外：由 build_blast_sounds.py 从录音剪出，这里不删它的文件，只在 sounds.txt 里登记。
用法：python3 -B tools/build_sounds.py [资源包目录]
"""

import sys
from pathlib import Path

import numpy as np

from sound_dsp import RATE, level, rng_for, samples_of, unit, warm_shape, write_wav
from sound_events import build_event_sounds
from sound_naval import build_naval_sounds
from sound_surfaces import build_surface_sounds

HEADER = "# 音效名 = 文件（随机挑一个）。由 tools/build_sounds.py 程序合成，可整体替换。"
RECORDED = {
    key: [f"{key.replace('.', '_')}_{n}.wav" for n in (1, 2, 3)]
    for key in ("blast.near", "blast.far")
}

# 与 client/audio/src/synth_turbine.rs 对齐：总长 2.5s，每 2.0s 叠接一段，首尾各淡 0.5s。
TURBINE_S = 2.5
TURBINE_STEP_S = 2.0
TURBINE_TONES = (
    (50.0, 0.30),
    (100.0, 0.34),
    (150.0, 0.14),
    (300.0, 0.07),
    (437.0, 0.04),
)
TURBINE_DB = -15.5


def _periodic_airflow(step, rng, low=110.0, high=680.0, order=3):
    """在长度为 step 的周期域内做零相位带通滤波，确保首尾无缝循环。"""
    white = rng.standard_normal(step)
    spec = np.fft.rfft(white)
    freqs = np.fft.rfftfreq(step, 1.0 / RATE) + 1e-9
    slope = 1.0 / np.sqrt(np.maximum(freqs, 25.0) / 25.0)
    slope[0] = 0.0
    bp = 1.0 / np.sqrt(1.0 + (low / freqs) ** (2 * order))
    bp /= np.sqrt(1.0 + (freqs / high) ** (2 * order))
    return unit(np.fft.irfft(spec * slope * bp, step))


def _turbine():
    """汽轮机嗡鸣：低频谐波加周期性柔和气流，在周期体上定响度后再铺开并施加线性叠接窗。"""
    step = samples_of(TURBINE_STEP_S)
    n = samples_of(TURBINE_S)
    edge = TURBINE_S - TURBINE_STEP_S
    t_loop = np.arange(step, dtype=np.float64) / RATE
    hum = np.zeros(step, dtype=np.float64)
    for freq, amp in TURBINE_TONES:
        hum += amp * np.sin(2.0 * np.pi * freq * t_loop)
    airflow = _periodic_airflow(step, rng_for("turbine:0"))
    loop_body = level(warm_shape(hum + airflow * 0.18, drive=1.12), TURBINE_DB)
    tiled = loop_body[np.arange(n) % step]
    t = np.arange(n, dtype=np.float64) / RATE
    env = np.minimum(t / edge, 1.0) * np.minimum((TURBINE_S - t) / edge, 1.0)
    return tiled * env


# 与 client/audio/src/synth_machine.rs 对齐：总长 1.2s，每 1.0s 叠接一段，首尾各淡 0.2s。
MACHINE_STEP_S = 1.0
MACHINE_EDGE_S = 0.2
MACHINE_DB = {"press": -17.0, "turn": -20.0, "shake": -20.0, "hum": -22.0}


def _machine(kind):
    """机器干活的一段短声：press 一下重击，turn 带齿的转动，shake 一阵阵哗啦，hum 低嗡。"""
    step = samples_of(MACHINE_STEP_S)
    n = samples_of(MACHINE_STEP_S + MACHINE_EDGE_S)
    at = np.arange(step, dtype=np.float64) / RATE
    rng = rng_for(f"machine.{kind}:0")

    def tone(freq):
        return np.sin(2.0 * np.pi * freq * at)

    if kind == "press":
        since = np.maximum(at - 0.4, 0.0)
        ring = np.where(at >= 0.4, np.exp(-since * 14.0), 0.0)
        body = ring * (tone(70) * 0.8 + tone(410) * 0.15 + _periodic_airflow(step, rng, 150, 2400) * 0.3)
        body += tone(60) * 0.04
    elif kind == "turn":
        air = _periodic_airflow(step, rng, 200, 1400)
        body = (tone(110) * 0.5 + tone(220) * 0.2 + air * 0.25) * (0.8 + 0.2 * tone(8))
    elif kind == "shake":
        body = _periodic_airflow(step, rng, 300, 2600) * (0.5 + 0.5 * tone(6)) ** 3
    else:
        body = tone(80) * 0.5 + tone(160) * 0.22 + _periodic_airflow(step, rng) * 0.12
    tiled = level(warm_shape(body, drive=1.12), MACHINE_DB[kind])[np.arange(n) % step]
    t = np.arange(n, dtype=np.float64) / RATE
    env = np.minimum(t / MACHINE_EDGE_S, 1.0)
    env = env * np.minimum((MACHINE_STEP_S + MACHINE_EDGE_S - t) / MACHINE_EDGE_S, 1.0)
    return tiled * env


def all_sounds():
    """返回全部定完响度的音效字典：{音效键: [采样数组...]}。"""
    raw = {}
    raw.update(build_surface_sounds())
    raw.update(build_event_sounds())
    raw.update(build_naval_sounds())
    out = {key: [level(clip, db) for clip in clips] for key, (clips, db) in raw.items()}
    # 汽轮机已在周期体上定响度，避免二次压限破坏首尾线性叠接关系。
    out["turbine"] = [_turbine()]
    out.update({f"machine.{k}": [_machine(k)] for k in MACHINE_DB})
    return out


def write_pack(pack_dir):
    """把全部音效和 sounds.txt 写入指定资源包目录。"""
    pack = Path(pack_dir)
    sounds = all_sounds()
    out = pack / "sounds"
    out.mkdir(parents=True, exist_ok=True)
    kept = {name for names in RECORDED.values() for name in names}
    for old in out.glob("*.wav"):
        if old.name not in kept:
            old.unlink()
    table = [HEADER]
    for key, clips in sounds.items():
        names = [f"{key.replace('.', '_')}_{idx + 1}.wav" for idx in range(len(clips))]
        for name, clip in zip(names, clips):
            write_wav(out / name, clip)
        table.append(f"{key} = {', '.join(names)}")
    table += [f"{key} = {', '.join(names)}" for key, names in RECORDED.items()]
    (pack / "sounds.txt").write_text("\n".join(table) + "\n", encoding="utf-8")
    return sounds


def main(argv):
    pack = Path(argv[1] if len(argv) > 1 else "assets/packs/default")
    sounds = write_pack(pack)
    total = sum(len(clips) for clips in sounds.values())
    print(f"已生成 {len(sounds)} 类、{total} 个音效到 {pack / 'sounds'}")


if __name__ == "__main__":
    main(sys.argv)
