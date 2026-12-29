"""海战音效（8 类、21 个变体）的确定性程序化物理合成配方。

零外部录音依赖，仅使用标准库、numpy 与 sound_dsp 原语。
"""

import numpy as np

from sound_dsp import (
    RATE,
    bandpass,
    bubble_chirp,
    fade,
    grain_cloud,
    highpass,
    lowpass,
    mallet_click,
    mix_norm,
    modal_hit,
    pink_noise,
    pitch_tone,
    rng_for,
    samples_of,
    soft_brush,
    unit,
    warm_shape,
)


def _cannon_fire(rng, heavy):
    dur = float(rng.uniform(1.55, 1.85) if heavy else rng.uniform(0.95, 1.15))
    n = samples_of(dur)
    t = np.arange(n, dtype=np.float64) / RATE
    f_start = rng.uniform(82, 98) if heavy else rng.uniform(128, 152)
    f_end = 26.0 if heavy else 44.0
    decay = 0.28 if heavy else 0.14
    boom = pitch_tone(n, f_start, f_end, decay, harm2=0.38, harm3=0.14, attack_ms=2.2)

    crack_src = bandpass(pink_noise(n, rng), 260 if heavy else 420, 3200 if heavy else 4200, order=3)
    crack_env = (1.0 - np.exp(-t / 0.0025)) * np.exp(-t / (0.095 if heavy else 0.055))
    crack = unit(crack_src * crack_env)

    roar_src = lowpass(pink_noise(n, rng), 360 if heavy else 540, order=3)
    roar_env = (1.0 - np.exp(-t / 0.015)) * np.exp(-t / (0.48 if heavy else 0.26))
    roar = unit(roar_src * roar_env)

    breech = mallet_click(n, 700, 1900, 5.5, rng)
    ring_freqs = [168.0, 294.0, 462.0] if heavy else [260.0, 455.0, 710.0]
    ring = modal_hit(n, ring_freqs, [0.32, 0.20, 0.10], [0.22, 0.15, 0.09], rng, detune=0.008)

    sig = mix_norm(
        (boom, 1.0, 0.0),
        (crack, 0.85 if heavy else 0.78, 0.0),
        (roar, 0.78 if heavy else 0.62, 0.012),
        (breech, 0.35, 0.0),
        (ring, 0.22 if heavy else 0.26, 0.004),
    )
    drive = 1.65 if heavy else 1.45
    return fade(warm_shape(sig, drive=drive), 0.0015, 0.18 if heavy else 0.11)


def _armor_hit(rng):
    n = samples_of(float(rng.uniform(0.72, 0.88)))
    thud = pitch_tone(n, rng.uniform(135, 165), 42.0, 0.085, harm2=0.25, attack_ms=1.5)
    base = float(rng.uniform(410, 520))
    ratios = [1.0, 1.41, 1.93, 2.76, 3.68, 4.92]
    amps = [0.75, 0.62, 0.48, 0.38, 0.26, 0.18]
    decays = [0.36, 0.28, 0.22, 0.16, 0.12, 0.08]
    clang = modal_hit(n, [base * r for r in ratios], amps, decays, rng, detune=0.012, pitch_bend=0.08)

    # 火花与跳弹尖啸：高频滑音 + 短促金属颗粒簇。
    whine = pitch_tone(
        samples_of(0.32),
        rng.uniform(2200, 3100),
        rng.uniform(760, 1180),
        0.13,
        harm2=0.12,
        attack_ms=2.0,
    )
    sparks = highpass(
        grain_cloud(n, 24, (5, 14), 1900, 6200, "early", rng, spread=0.72, q_rel=0.28, tone_mix=0.08),
        1400,
        order=3,
    )
    click = mallet_click(n, 1600, 4600, 4.0, rng)
    sig = mix_norm(
        (thud, 0.82, 0.0),
        (clang, 0.92, 0.0),
        (whine, 0.28, 0.008),
        (sparks, 0.46, 0.005),
        (click, 0.50, 0.0),
    )
    return fade(warm_shape(sig, drive=1.45), 0.001, 0.09)


def _hull_hit(rng):
    n = samples_of(float(rng.uniform(0.68, 0.84)))
    t = np.arange(n, dtype=np.float64) / RATE
    thump = pitch_tone(n, rng.uniform(118, 148), 38.0, 0.11, harm2=0.30, attack_ms=2.0)
    wood_freqs = [rng.uniform(180, 230), rng.uniform(340, 430), rng.uniform(590, 740)]
    crunch_body = modal_hit(n, wood_freqs, [0.7, 0.5, 0.3], [0.16, 0.11, 0.07], rng, detune=0.02)
    splinters = grain_cloud(
        n,
        30,
        (7, 22),
        480,
        3600,
        "early",
        rng,
        spread=0.82,
        q_rel=0.34,
        tone_mix=0.04,
    )
    blast_env = (1.0 - np.exp(-t / 0.004)) * np.exp(-t / 0.16)
    blast = soft_brush(n, 180, 1450, blast_env, rng)
    sig = mix_norm(
        (thump, 0.92, 0.0),
        (crunch_body, 0.68, 0.0),
        (splinters, 0.78, 0.008),
        (blast, 0.56, 0.0),
    )
    return fade(warm_shape(sig, drive=1.35), 0.0015, 0.09)


def _seam_burst(rng):
    n = samples_of(float(rng.uniform(0.95, 1.15)))
    t = np.arange(n, dtype=np.float64) / RATE
    pop = pitch_tone(n, rng.uniform(170, 210), 34.0, 0.16, harm2=0.40, attack_ms=1.2)
    # 铆钉崩裂与钢板撕开的短促尖锐共鸣。
    tear_src = bandpass(pink_noise(n, rng), 900, 4200, order=3)
    tear_env = (1.0 - np.exp(-t / 0.008)) * np.exp(-t / 0.22)
    tear = unit(tear_src * tear_env)
    f0 = float(rng.uniform(520, 660))
    rivets = modal_hit(
        n,
        [f0, f0 * 1.62, f0 * 2.41, f0 * 3.35],
        [0.82, 0.66, 0.44, 0.30],
        [0.38, 0.28, 0.18, 0.11],
        rng,
        detune=0.025,
        pitch_bend=-0.10,
    )
    shards = grain_cloud(n, 28, (6, 18), 1100, 5200, "mid", rng, spread=0.85, q_rel=0.30, tone_mix=0.07)
    sig = mix_norm((pop, 0.96, 0.0), (tear, 0.74, 0.006), (rivets, 0.85, 0.0), (shards, 0.52, 0.03))
    return fade(warm_shape(sig, drive=1.55), 0.001, 0.12)


def _water_column(rng):
    n = samples_of(float(rng.uniform(1.35, 1.60)))
    t = np.arange(n, dtype=np.float64) / RATE
    plunge = pitch_tone(n, rng.uniform(135, 165), 36.0, 0.19, harm2=0.22, attack_ms=3.0)
    # 水柱轰然冲起再哗啦回落的双段包络。
    rise = (1.0 - np.exp(-t / 0.035)) * np.exp(-t / 0.55)
    fall = np.exp(-0.5 * ((t - 0.52) / 0.28) ** 2)
    column = soft_brush(n, 160, 2650, np.clip(rise + 0.55 * fall, 0.0, 1.2), rng)
    spray = soft_brush(n, 850, 4600, (1.0 - np.exp(-t / 0.018)) * np.exp(-t / 0.32), rng)
    layers = [(plunge, 0.88, 0.0), (column, 0.92, 0.0), (spray, 0.62, 0.02)]
    for i in range(14):
        f0 = float(rng.uniform(220, 760))
        b = bubble_chirp(
            samples_of(0.11),
            f0,
            float(rng.uniform(6.5, 11.5)),
            float(rng.uniform(0.028, 0.056)),
        )
        layers.append((b, float(rng.uniform(0.20, 0.44)) * (0.95 ** i), float(rng.uniform(0.08, 0.95))))
    return fade(warm_shape(mix_norm(*layers), drive=1.18), 0.003, 0.18)


def _flood_rush(rng):
    n = samples_of(float(rng.uniform(1.05, 1.25)))
    t = np.arange(n, dtype=np.float64) / RATE
    env = (1.0 - np.exp(-t / 0.05)) * np.exp(-t / 0.62)
    gush = soft_brush(n, 140, 1650, env, rng)
    low = lowpass(pink_noise(n, rng), 280, order=3) * env
    layers = [(gush, 0.90, 0.0), (unit(low), 0.52, 0.0)]
    for i in range(12):
        b = bubble_chirp(
            samples_of(0.12),
            float(rng.uniform(180, 520)),
            float(rng.uniform(6.0, 10.5)),
            float(rng.uniform(0.032, 0.062)),
        )
        layers.append((b, float(rng.uniform(0.28, 0.52)), float(rng.uniform(0.04, 0.82))))
    return fade(warm_shape(mix_norm(*layers), drive=1.12), 0.01, 0.16)


def _flood_lap(rng):
    n = samples_of(float(rng.uniform(0.85, 1.05)))
    t = np.arange(n, dtype=np.float64) / RATE
    slosh_env = np.sin(np.pi * np.clip(t / (n / RATE), 0.0, 1.0)) ** 1.4
    slosh = soft_brush(n, 180, 1100, slosh_env, rng)
    # 轻微船壳受力木铁吱呀声。
    creak = pitch_tone(
        samples_of(0.28),
        rng.uniform(112, 138),
        rng.uniform(90, 112),
        0.16,
        harm2=0.22,
        attack_ms=18.0,
    )
    layers = [(slosh, 0.72, 0.0), (creak, 0.30, float(rng.uniform(0.18, 0.42)))]
    for i in range(7):
        b = bubble_chirp(
            samples_of(0.10),
            float(rng.uniform(210, 480)),
            float(rng.uniform(6.2, 10.0)),
            float(rng.uniform(0.030, 0.055)),
        )
        layers.append((b, float(rng.uniform(0.25, 0.44)), float(rng.uniform(0.06, 0.65))))
    return fade(warm_shape(mix_norm(*layers), drive=1.08), 0.02, 0.14)


def build_naval_sounds():
    """生成全部海战音效，返回 {音效键: ([片段...], 目标响度dB)}。

    按声学类别分前缀（naval_fire / naval_hit / naval_splash / naval_flood），避免混音器同类限流相互吞音。
    """
    return {
        "naval_fire.light": ([_cannon_fire(rng_for(f"naval_fire.light:{i}"), False) for i in range(3)], -15.0),
        "naval_fire.heavy": ([_cannon_fire(rng_for(f"naval_fire.heavy:{i}"), True) for i in range(3)], -13.0),
        "naval_hit.armor": ([_armor_hit(rng_for(f"naval_hit.armor:{i}")) for i in range(3)], -14.5),
        "naval_hit.hull": ([_hull_hit(rng_for(f"naval_hit.hull:{i}")) for i in range(3)], -15.0),
        "naval_hit.seam": ([_seam_burst(rng_for(f"naval_hit.seam:{i}")) for i in range(2)], -13.5),
        "naval_splash.column": ([_water_column(rng_for(f"naval_splash.column:{i}")) for i in range(3)], -14.5),
        "naval_flood.rush": ([_flood_rush(rng_for(f"naval_flood.rush:{i}")) for i in range(2)], -16.5),
        "naval_flood.lap": ([_flood_lap(rng_for(f"naval_flood.lap:{i}")) for i in range(2)], -21.0),
    }
