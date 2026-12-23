//! 将 [`DungeonLayout`] 展开为紧凑 [`Piece`] 原语列表。
//!
//! 负责房间模板旋转变换、房间微变体装饰、物理贴合门洞开挖、
//! 隧道直段石砖/台阶合并，以及 [`FixtureKind::SignalSlot`] 与语义 [`Tag`] 挂载。

use crate::graph::NodeKind;
use crate::ir::{FixtureKind, Piece, Rot4, SignalRole, SlotFallback, Tag};
use crate::palette::MatToken;
use crate::socket::{rotate_xz, Dir6, PlacedModule};
use crate::stitch::{merge_runs, DungeonLayout, RoomVariant};

fn transform_piece(p: Piece, origin: [i16; 3], rot: Rot4) -> Piece {
    match p {
        Piece::Cuboid {
            min,
            max,
            token,
            flags,
        } => {
            let (a, b) = (rotate_xz(min, rot), rotate_xz(max, rot));
            Piece::Cuboid {
                min: [
                    origin[0] + a[0].min(b[0]),
                    origin[1] + a[1].min(b[1]),
                    origin[2] + a[2].min(b[2]),
                ],
                max: [
                    origin[0] + a[0].max(b[0]),
                    origin[1] + a[1].max(b[1]),
                    origin[2] + a[2].max(b[2]),
                ],
                token,
                flags,
            }
        }
        Piece::HollowBox {
            min,
            max,
            wall,
            air,
        } => {
            let (a, b) = (rotate_xz(min, rot), rotate_xz(max, rot));
            Piece::HollowBox {
                min: [
                    origin[0] + a[0].min(b[0]),
                    origin[1] + a[1].min(b[1]),
                    origin[2] + a[2].min(b[2]),
                ],
                max: [
                    origin[0] + a[0].max(b[0]),
                    origin[1] + a[1].max(b[1]),
                    origin[2] + a[2].max(b[2]),
                ],
                wall,
                air,
            }
        }
        other => other,
    }
}

fn slot(pos: [i16; 3], rot: Rot4, role: SignalRole, fallback: SlotFallback, tag: u16) -> Piece {
    Piece::Fixture {
        pos,
        rot,
        kind: FixtureKind::SignalSlot { role, fallback },
        tag,
    }
}

fn emit_module_extras(m: &PlacedModule, v: RoomVariant, out: &mut Vec<Piece>) {
    let o = m.origin;
    if v.pillars > 0 {
        for &(px, pz) in &[(-2i16, -2i16), (2, -2), (-2, 2), (2, 2)] {
            if v.pillars == 2 && pz < 0 {
                continue;
            }
            out.push(Piece::Cuboid {
                min: [o[0] + px, o[1] + 1, o[2] + pz],
                max: [o[0] + px, m.bounds[1][1] - 1, o[2] + pz],
                token: MatToken::Pillar,
                flags: 0,
            });
        }
    }
    if v.collapsed_pit {
        out.push(Piece::Cuboid {
            min: [o[0] + 1, o[1], o[2] + 1],
            max: [o[0] + 1, o[1], o[2] + 1],
            token: MatToken::Rubble,
            flags: 0,
        });
    }
    match m.template.kind {
        NodeKind::Entrance => out.push(Piece::Fixture {
            pos: [o[0], o[1] + 1, o[2]],
            rot: m.rot,
            kind: FixtureKind::Lantern,
            tag: 0,
        }),
        NodeKind::Challenge => {
            let t = Tag::DarkChamber.as_u16();
            out.push(slot(
                [o[0] + 2, o[1] + 1, o[2] + 2],
                m.rot,
                SignalRole::PressurePlate,
                SlotFallback::Marker,
                t,
            ));
            out.push(slot(
                [o[0] - 2, o[1] + 1, o[2] + 2],
                m.rot,
                SignalRole::Lamp,
                SlotFallback::Torch,
                t,
            ));
        }
        NodeKind::ShortcutGate => {
            out.push(slot(
                [o[0] + 1, o[1] + 1, o[2] + 1],
                m.rot,
                SignalRole::Lever,
                SlotFallback::Door,
                0,
            ));
            out.push(slot(
                [o[0] - 1, o[1] + 1, o[2] - 1],
                m.rot,
                SignalRole::Latch,
                SlotFallback::CrackedBrick,
                0,
            ));
        }
        NodeKind::BranchVault => {
            let t = Tag::ArchiveSlot.as_u16();
            let (rx, rz) = (m.bounds[1][0] - 1, m.bounds[1][2] - 1);
            out.push(Piece::Fixture {
                pos: [rx, o[1] + 1, rz],
                rot: m.rot,
                kind: FixtureKind::SealedChest,
                tag: t,
            });
            out.push(slot(
                [o[0] + 1, o[1] + 1, o[2] - 1],
                m.rot,
                SignalRole::Button,
                SlotFallback::Hatch,
                t,
            ));
        }
        NodeKind::CoreChamber => {
            let t = Tag::InscriptionAltar.as_u16();
            out.push(Piece::Fixture {
                pos: [o[0], o[1] + 2, o[2]],
                rot: m.rot,
                kind: FixtureKind::SealedArchive,
                tag: t,
            });
            out.push(slot(
                [o[0] + 2, o[1] + 1, o[2]],
                m.rot,
                SignalRole::Wire,
                SlotFallback::Marker,
                t,
            ));
        }
        NodeKind::Hall | NodeKind::Corridor | NodeKind::Shaft => {
            if v.slot_style == 2 {
                out.push(slot(
                    [o[0] + 1, o[1] + 1, o[2]],
                    m.rot,
                    SignalRole::Lamp,
                    SlotFallback::Torch,
                    0,
                ));
            }
        }
    }
}

/// 将 [`DungeonLayout`] 展开为可交由 `compile_site_pieces` 分桶的紧凑 [`Piece`] 列表。
pub fn layout_pieces(layout: &DungeonLayout) -> Vec<Piece> {
    let mut out = Vec::new();
    for (m, &v) in layout.modules.iter().zip(layout.variants.iter()) {
        for &p in m.template.base_pieces {
            out.push(transform_piece(p, m.origin, m.rot));
        }
        emit_module_extras(m, v, &mut out);
    }
    for d in &layout.docked {
        let half = i16::from(d.w.saturating_sub(1)) / 2;
        let top = i16::from(d.h.max(2)) - 1;
        let (dx, dz) = match d.dir {
            Dir6::PosX | Dir6::NegX => (0, half),
            _ => (half, 0),
        };
        let min = [
            d.from_pos[0].min(d.to_pos[0]) - dx,
            d.from_pos[1].min(d.to_pos[1]),
            d.from_pos[2].min(d.to_pos[2]) - dz,
        ];
        let max = [
            d.from_pos[0].max(d.to_pos[0]) + dx,
            d.from_pos[1].max(d.to_pos[1]) + top,
            d.from_pos[2].max(d.to_pos[2]) + dz,
        ];
        out.push(Piece::Cuboid {
            min: [min[0], min[1] - 1, min[2]],
            max: [max[0], min[1] - 1, max[2]],
            token: MatToken::Floor,
            flags: 0,
        });
        out.push(Piece::Cuboid {
            min,
            max,
            token: MatToken::Air,
            flags: 0,
        });
    }
    for t in &layout.tunnels {
        for (a, b) in merge_runs(&t.path) {
            let min = [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])];
            let max = [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])];
            if min[1] != max[1] {
                out.push(Piece::Cuboid {
                    min: [min[0] + 1, min[1], min[2]],
                    max: [max[0] + 1, max[1], max[2]],
                    token: MatToken::Stair,
                    flags: 0,
                });
            } else {
                out.push(Piece::Cuboid {
                    min: [min[0], min[1] - 1, min[2]],
                    max: [max[0], min[1] - 1, max[2]],
                    token: MatToken::Floor,
                    flags: 0,
                });
            }
            out.push(Piece::Cuboid {
                min,
                max: [max[0], max[1] + 2, max[2]],
                token: MatToken::Air,
                flags: 0,
            });
        }
    }
    out
}
