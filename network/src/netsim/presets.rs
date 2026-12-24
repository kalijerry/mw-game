//! 常见弱网模拟预设（含跨国线路），供调试器一键切换。

use super::Line;

/// 一条具名线路预设。
#[derive(Clone, Copy, Debug)]
pub struct Preset {
    /// 稳定标识，用于探针协议与脚本传参。
    pub id: &'static str,
    /// 面向开发者的简短中文标签。
    pub label: &'static str,
    /// 线路参数。
    pub line: Line,
}

/// 调试器默认提供的常用线路预设。
pub const PRESETS: &[Preset] = &[
    Preset {
        id: "lan",
        label: "局域网",
        line: Line {
            rtt_ms: 5,
            loss: 0.0,
            server_up_mbps: 0.0,
            client_up_mbps: 0.0,
        },
    },
    Preset {
        id: "broadband",
        label: "宽带",
        line: Line {
            rtt_ms: 40,
            loss: 0.002,
            server_up_mbps: 0.0,
            client_up_mbps: 0.0,
        },
    },
    Preset {
        id: "mobile4g",
        label: "移动 4G",
        line: Line {
            rtt_ms: 90,
            loss: 0.01,
            server_up_mbps: 20.0,
            client_up_mbps: 5.0,
        },
    },
    Preset {
        id: "weak",
        label: "弱网 (250ms / 3%)",
        line: Line {
            rtt_ms: 250,
            loss: 0.03,
            server_up_mbps: 2.0,
            client_up_mbps: 0.5,
        },
    },
    Preset {
        id: "cross_country",
        label: "跨国线路",
        line: Line {
            rtt_ms: 280,
            loss: 0.015,
            server_up_mbps: 20.0,
            client_up_mbps: 5.0,
        },
    },
    Preset {
        id: "severe",
        label: "极差",
        line: Line {
            rtt_ms: 450,
            loss: 0.05,
            server_up_mbps: 1.0,
            client_up_mbps: 0.3,
        },
    },
];

/// 按标识查找预设。
pub fn find_preset(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}
