//! 15 张原创可收集音乐唱片的静态规格表（曲目编号与比较器信号强度 1–15 一一对应）。

/// 一张原创音乐唱片的静态规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiscSpec {
    /// 曲目编号与比较器模拟强度（1..=15）。
    pub track: u8,
    /// 稳定物品键名。
    pub key: &'static str,
    /// 曲目时长（游戏毫秒），与 `mw-audio` 程序合成时长一致。
    pub duration_ms: u32,
}

/// 全部 15 张原创音乐唱片，下标 `track - 1` 与比较器输出强度一一对应。
pub const DISCS: [DiscSpec; 15] = [
    DiscSpec {
        track: 1,
        key: "music_disc_hearth",
        duration_ms: 24_000,
    },
    DiscSpec {
        track: 2,
        key: "music_disc_moss",
        duration_ms: 22_000,
    },
    DiscSpec {
        track: 3,
        key: "music_disc_glacier",
        duration_ms: 26_000,
    },
    DiscSpec {
        track: 4,
        key: "music_disc_aurora",
        duration_ms: 24_000,
    },
    DiscSpec {
        track: 5,
        key: "music_disc_stone",
        duration_ms: 24_000,
    },
    DiscSpec {
        track: 6,
        key: "music_disc_archive",
        duration_ms: 22_000,
    },
    DiscSpec {
        track: 7,
        key: "music_disc_anvil",
        duration_ms: 20_000,
    },
    DiscSpec {
        track: 8,
        key: "music_disc_chamber",
        duration_ms: 24_000,
    },
    DiscSpec {
        track: 9,
        key: "music_disc_sulfur",
        duration_ms: 22_000,
    },
    DiscSpec {
        track: 10,
        key: "music_disc_cinder",
        duration_ms: 24_000,
    },
    DiscSpec {
        track: 11,
        key: "music_disc_prism",
        duration_ms: 26_000,
    },
    DiscSpec {
        track: 12,
        key: "music_disc_rime",
        duration_ms: 28_000,
    },
    DiscSpec {
        track: 13,
        key: "music_disc_tide",
        duration_ms: 24_000,
    },
    DiscSpec {
        track: 14,
        key: "music_disc_warden",
        duration_ms: 22_000,
    },
    DiscSpec {
        track: 15,
        key: "music_disc_crown",
        duration_ms: 26_000,
    },
];
