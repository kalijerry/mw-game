//! 钢板的载荷由车队在物理步结算。普通格的拆分、箱子和机器的迁移与撞碎共用交接日志。

use crate::authority::exec_deck_drops::change_craft;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::ChunkEdits;
use crate::authority::AuthorityGrants;
use anyhow::Result;
use mw_fleet::{Lost, Outcome, ShellImpact, SpaceKey};
use mw_gunnery::Pose;
use mw_session::PlayerId;
use mw_world::{BlockPos, Coord, AIR};

/// 高爆的邻板载荷在车队内分配，那里没有玩家权限。爆圈碰到受保护的钢板时，
/// 只把载荷交给已核准的直击板。普通碎块仍逐格授权，穿甲弹不查邻格。
fn authorized_blast(
    hit: BlockPos,
    mut impact: ShellImpact,
    allows: impl Fn(BlockPos) -> bool,
) -> ShellImpact {
    let radius = impact.blast_radius;
    if radius <= 0.0 {
        return impact;
    }
    // 装甲解算会重新求交点。以邻板中心到受击格的最短距离覆盖格内所有可能的交点。
    let reach = (radius + 0.5).floor() as i32;
    for x in -reach..=reach {
        for y in -reach..=reach {
            for z in -reach..=reach {
                let offset = [x, y, z];
                let near = offset.map(|v| (v.abs() as f32 - 0.5).max(0.0));
                let dist2: f32 = near.iter().map(|v| v * v).sum();
                if offset != [0; 3] && dist2 < radius * radius && !allows(hit.offset(offset)) {
                    impact.blast_radius = 0.0;
                    return impact;
                }
            }
        }
    }
    impact
}

/// 按当前船姿把局部格中心换回世界区块，钢板和普通碎块使用同一份权限。
fn gun_hit_point(
    grants: &AuthorityGrants,
    pose: &Pose,
    p: BlockPos,
    player: PlayerId,
) -> Option<[f64; 3]> {
    let at = pose.point_out([p.x, p.y, p.z].map(|v| v as f64 + 0.5));
    let [x, y, z] = at.map(|v| v.floor() as Coord);
    grants
        .may_edit(player, BlockPos::new(x, y, z).chunk())
        .then_some(at)
}

impl AuthorityState {
    pub(in crate::authority) fn strike_plate(
        &mut self,
        fragments: &[SpaceKey],
        p: BlockPos,
        impact: ShellImpact,
        player: PlayerId,
    ) {
        // 船拆开后局部格与朝向保留，按这块钢板现在所在的碎片排队。
        let Some(yard) = &self.decks.yard else {
            return;
        };
        let Some(key) = fragments.iter().find_map(|&key| {
            let block = self.decks.spaces.get(key)?.get(p);
            yard.catalog.hull_plate(block).map(|_| key)
        }) else {
            return;
        };
        let (Some(pose), Some(space)) = (yard.fleet.pose(key), self.decks.spaces.get(key)) else {
            return;
        };
        if gun_hit_point(&self.grants, &pose, p, player).is_none() {
            return;
        }
        let impact = authorized_blast(p, impact, |cell| {
            yard.catalog.hull_plate(space.get(cell)).is_none()
                || gun_hit_point(&self.grants, &pose, cell, player).is_some()
        });
        if let Some(yard) = &mut self.decks.yard {
            // 射线已在附着空间内，车头旋转只在车队做一次。冻结时也不直接挖掉钢板。
            yard.fleet.shell(key, impact);
        }
    }

    pub(in crate::authority) fn break_hull(
        &mut self,
        fragments: &mut Vec<SpaceKey>,
        cells: &[BlockPos],
        player: PlayerId,
    ) -> Result<()> {
        let pre = self.space_drop_poses();
        let mut out = Outcome::default();
        for &p in cells {
            // 前面的穿孔可能已将后续命中格切到新碎片，局部坐标不变。
            let Some((key, block)) = fragments.iter().find_map(|&k| {
                let b = self.decks.spaces.get(k)?.get(p);
                (b != AIR).then_some((k, b))
            }) else {
                continue;
            };
            let Some(pose) = self.decks.yard.as_ref().and_then(|y| y.fleet.pose(key)) else {
                continue;
            };
            let Some(at) = gun_hit_point(&self.grants, &pose, p, player) else {
                continue;
            };
            // 已冻结或编辑失败时该格会复原，不能重复发掉落。
            let Ok(more) = change_craft(self, key, p, AIR) else {
                continue;
            };
            fragments.extend(more.split.iter().map(|&(_, new)| new));
            out.lost.push(Lost {
                block,
                at,
                from: (key, p),
            });
            out.lost.extend(more.lost);
            out.gone.extend(more.gone);
            out.split.extend(more.split);
        }
        if out.lost.is_empty() {
            return Ok(());
        }
        let drops = self.gone_space_drops_payload(&out.gone, &pre);
        self.settle_with_drops(None, &ChunkEdits::new(), &out, drops)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_fleet::ShellKind;

    fn shell() -> ShellImpact {
        ShellImpact {
            kind: ShellKind::He,
            ray_origin: [0.9, 0.5, -0.01],
            ray_dir: [0., 0., 1.],
            penetration: 0.2,
            impulse_mag: 25.,
            contact_duration_s: 0.02,
            blast_radius: 1.5,
        }
    }

    #[test]
    fn blast_cannot_spread_to_a_plate_across_the_grant_boundary() {
        let hit = BlockPos::new(0, 0, 0);
        let adjacent = hit.offset([1, 0, 0]);
        // 两块板在船上同一区块，船驶到边界后分属世界区块 -1 和 0。
        let pose = Pose {
            at: [-1., 0., 0.],
            ..Pose::REST
        };
        let mut grants = AuthorityGrants::new();
        let player = PlayerId(7);
        grants
            .grant([1; 32], player, 1, BlockPos::new(-1, 0, 0).chunk())
            .unwrap();
        assert!(gun_hit_point(&grants, &pose, hit, player).is_some());
        assert!(gun_hit_point(&grants, &pose, adjacent, player).is_none());
        let load = |grants: &AuthorityGrants| {
            authorized_blast(hit, shell(), |p| {
                p != adjacent || gun_hit_point(grants, &pose, p, player).is_some()
            })
        };
        let guarded = load(&grants);
        assert_eq!(
            guarded,
            ShellImpact {
                blast_radius: 0.,
                ..shell()
            }
        );
        grants.grant([1; 32], player, 1, hit.chunk()).unwrap();
        assert_eq!(load(&grants), shell());

        // 更远的板中心距受击格至少 1.5 格，不分担本发载荷。
        let far = hit.offset([2, 0, 0]);
        assert_eq!(authorized_blast(hit, shell(), |p| p != far), shell());
    }

    #[test]
    fn armor_piercing_rounds_never_probe_adjacent_plates() {
        let ap = ShellImpact {
            kind: ShellKind::Ap,
            blast_radius: 0.,
            ..shell()
        };
        let hit = BlockPos::new(15, 0, 0);
        assert_eq!(authorized_blast(hit, ap, |_| panic!("穿甲弹不应扩散")), ap);
    }
}
