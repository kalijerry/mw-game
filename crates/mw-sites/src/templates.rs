//! 模块化地牢房间模板常量表。
//!
//! 全部模板使用紧凑 Rust 常量（[`Piece::HollowBox`] 与 [`Piece::Cuboid`]）声明，
//! 零文本解析开销；所有水平端口位于 `y = 1`，竖井底层端口位于 `y = -LEVEL_HEIGHT + 1`。

use crate::graph::NodeKind;
use crate::ir::Piece;
use crate::palette::MatToken;
use crate::socket::{Dir6, Port, SocketClass, LEVEL_HEIGHT};

/// 单个可旋转模块化房间模板定义。
#[derive(Clone, Copy, Debug)]
pub struct ModuleTemplate {
    /// 模板短标识符。
    pub id: &'static str,
    /// 适用的抽象图节点类型。
    pub kind: NodeKind,
    /// 局部包围盒最小角（含）。
    pub min: [i16; 3],
    /// 局部包围盒最大角（含）。
    pub max: [i16; 3],
    /// 对外连接端口列表。
    pub ports: &'static [Port],
    /// 基础结构几何原语（墙壳、地板、固定阶梯等）。
    pub base_pieces: &'static [Piece],
}

const fn hb(min: [i16; 3], max: [i16; 3], wall: MatToken) -> Piece {
    Piece::HollowBox {
        min,
        max,
        wall,
        air: true,
    }
}

const fn cb(min: [i16; 3], max: [i16; 3], token: MatToken) -> Piece {
    Piece::Cuboid {
        min,
        max,
        token,
        flags: 0,
    }
}

const fn hports4(hx: i16, hz: i16, y: i16, cls: SocketClass, w: u8, h: u8) -> [Port; 4] {
    [
        Port::new([0, y, hz], Dir6::PosZ, cls, w, h),
        Port::new([0, y, -hz], Dir6::NegZ, cls, w, h),
        Port::new([hx, y, 0], Dir6::PosX, cls, w, h),
        Port::new([-hx, y, 0], Dir6::NegX, cls, w, h),
    ]
}

const P_ENTRANCE: [Port; 4] = hports4(3, 3, 1, SocketClass::Arch, 3, 3);
const G_ENTRANCE: [Piece; 2] = [
    hb([-3, 0, -3], [3, 5, 3], MatToken::WallPrimary),
    cb([-2, 0, -2], [2, 0, 2], MatToken::Floor),
];

const P_CORRIDOR: [Port; 4] = hports4(2, 3, 1, SocketClass::Narrow, 3, 3);
const G_CORRIDOR: [Piece; 2] = [
    hb([-2, 0, -3], [2, 4, 3], MatToken::WallPrimary),
    cb([-1, 0, -2], [1, 0, 2], MatToken::Floor),
];

const P_HALL: [Port; 4] = hports4(4, 4, 1, SocketClass::Arch, 3, 3);
const G_HALL: [Piece; 2] = [
    hb([-4, 0, -4], [4, 7, 4], MatToken::WallPrimary),
    cb([-3, 0, -3], [3, 0, 3], MatToken::Floor),
];

const P_CHALLENGE: [Port; 4] = [
    Port::new([0, 1, 4], Dir6::PosZ, SocketClass::Arch, 3, 3),
    Port::new([0, 1, -4], Dir6::NegZ, SocketClass::Arch, 3, 3),
    Port::new([4, 1, 0], Dir6::PosX, SocketClass::Arch, 3, 3),
    Port::new([-4, 1, 0], Dir6::NegX, SocketClass::Aqueduct, 3, 3),
];
const G_CHALLENGE: [Piece; 2] = [
    hb([-4, 0, -4], [4, 6, 4], MatToken::WallAccent),
    cb([-3, 0, -3], [3, 0, 3], MatToken::Floor),
];

const P_VAULT: [Port; 4] = hports4(3, 3, 1, SocketClass::Narrow, 3, 3);
const G_VAULT: [Piece; 2] = [
    hb([-3, 0, -3], [3, 5, 3], MatToken::WallAccent),
    cb([-2, 0, -2], [2, 0, 2], MatToken::Floor),
];

const P_SHORTCUT: [Port; 4] = hports4(2, 2, 1, SocketClass::Narrow, 2, 3);
const G_SHORTCUT: [Piece; 2] = [
    hb([-2, 0, -2], [2, 4, 2], MatToken::WallAccent),
    cb([-1, 0, -1], [1, 0, 1], MatToken::Floor),
];

const P_CORE: [Port; 4] = hports4(5, 5, 1, SocketClass::Arch, 3, 4);
const G_CORE: [Piece; 3] = [
    hb([-5, 0, -5], [5, 7, 5], MatToken::WallAccent),
    cb([-4, 0, -4], [4, 0, 4], MatToken::Floor),
    cb([-1, 1, -1], [1, 1, 1], MatToken::Trim),
];

const SHAFT_LO: i16 = -LEVEL_HEIGHT + 1;
const P_SHAFT: [Port; 10] = [
    Port::new([0, 1, 2], Dir6::PosZ, SocketClass::Arch, 2, 3),
    Port::new([0, 1, -2], Dir6::NegZ, SocketClass::Arch, 2, 3),
    Port::new([2, 1, 0], Dir6::PosX, SocketClass::Arch, 2, 3),
    Port::new([-2, 1, 0], Dir6::NegX, SocketClass::Arch, 2, 3),
    Port::new([0, SHAFT_LO, 2], Dir6::PosZ, SocketClass::Arch, 2, 3),
    Port::new([0, SHAFT_LO, -2], Dir6::NegZ, SocketClass::Arch, 2, 3),
    Port::new([2, SHAFT_LO, 0], Dir6::PosX, SocketClass::Arch, 2, 3),
    Port::new([-2, SHAFT_LO, 0], Dir6::NegX, SocketClass::Arch, 2, 3),
    Port::new([0, 5, 0], Dir6::PosY, SocketClass::Shaft, 2, 2),
    Port::new([0, -LEVEL_HEIGHT, 0], Dir6::NegY, SocketClass::Shaft, 2, 2),
];
const G_SHAFT: [Piece; 7] = [
    hb([-2, -LEVEL_HEIGHT, -2], [2, 5, 2], MatToken::WallPrimary),
    cb(
        [-1, -LEVEL_HEIGHT, -1],
        [1, -LEVEL_HEIGHT, 1],
        MatToken::Floor,
    ),
    cb([0, SHAFT_LO, 0], [0, 1, 0], MatToken::Pillar),
    cb([0, 0, 1], [0, 0, 1], MatToken::Floor),
    cb([0, 0, -1], [0, 0, -1], MatToken::Floor),
    cb([1, 0, 0], [1, 0, 0], MatToken::Floor),
    cb([-1, 0, 0], [-1, 0, 0], MatToken::Floor),
];

/// 内置基础房间模块模板清单。
pub const MODULE_TEMPLATES: [ModuleTemplate; 8] = [
    ModuleTemplate {
        id: "entrance_std",
        kind: NodeKind::Entrance,
        min: [-3, 0, -3],
        max: [3, 5, 3],
        ports: &P_ENTRANCE,
        base_pieces: &G_ENTRANCE,
    },
    ModuleTemplate {
        id: "corridor_std",
        kind: NodeKind::Corridor,
        min: [-2, 0, -3],
        max: [2, 4, 3],
        ports: &P_CORRIDOR,
        base_pieces: &G_CORRIDOR,
    },
    ModuleTemplate {
        id: "hall_std",
        kind: NodeKind::Hall,
        min: [-4, 0, -4],
        max: [4, 7, 4],
        ports: &P_HALL,
        base_pieces: &G_HALL,
    },
    ModuleTemplate {
        id: "challenge_std",
        kind: NodeKind::Challenge,
        min: [-4, 0, -4],
        max: [4, 6, 4],
        ports: &P_CHALLENGE,
        base_pieces: &G_CHALLENGE,
    },
    ModuleTemplate {
        id: "vault_std",
        kind: NodeKind::BranchVault,
        min: [-3, 0, -3],
        max: [3, 5, 3],
        ports: &P_VAULT,
        base_pieces: &G_VAULT,
    },
    ModuleTemplate {
        id: "shortcut_std",
        kind: NodeKind::ShortcutGate,
        min: [-2, 0, -2],
        max: [2, 4, 2],
        ports: &P_SHORTCUT,
        base_pieces: &G_SHORTCUT,
    },
    ModuleTemplate {
        id: "core_std",
        kind: NodeKind::CoreChamber,
        min: [-5, 0, -5],
        max: [5, 7, 5],
        ports: &P_CORE,
        base_pieces: &G_CORE,
    },
    ModuleTemplate {
        id: "shaft_std",
        kind: NodeKind::Shaft,
        min: [-2, -LEVEL_HEIGHT, -2],
        max: [2, 5, 2],
        ports: &P_SHAFT,
        base_pieces: &G_SHAFT,
    },
];

/// 获取指定节点类型对应的标准模板。
pub fn template_for(kind: NodeKind) -> &'static ModuleTemplate {
    let idx = match kind {
        NodeKind::Entrance => 0,
        NodeKind::Corridor => 1,
        NodeKind::Hall => 2,
        NodeKind::Challenge => 3,
        NodeKind::BranchVault => 4,
        NodeKind::ShortcutGate => 5,
        NodeKind::CoreChamber => 6,
        NodeKind::Shaft => 7,
    };
    &MODULE_TEMPLATES[idx]
}
