//! 钢板的载荷由车队在物理步结算。普通格的拆分、箱子和机器的迁移与撞碎共用交接日志。

use crate::authority::exec_deck_drops::change_craft;
use crate::authority::exec_gun::Shooter;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::ChunkEdits;
use crate::authority::AuthorityGrants;
use anyhow::Result;
use mw_fleet::{Lost, Outcome, ShellImpact, SpaceKey};
use mw_gunnery::Pose;
use mw_session::PlayerId;
use mw_world::{BlockPos, ChunkPos, Coord, AIR};

/// 穿甲和高爆的载荷都可能沿条带、接缝传遍整片装甲。车队解算时无法逐格鉴权，
/// 因而必须在排队前保证这艘船上的所有钢板均可受损。
fn armor_allowed<I: IntoIterator<Item = BlockPos>>(
    grants: &AuthorityGrants,
    player: PlayerId,
    pose: &Pose,
    (lo, hi): ([i32; 3], [i32; 3]),
    plates: impl FnOnce() -> I,
) -> bool {
    // 先用车队的修订缓存。把局部包围盒八角转到世界坐标，连中间区块一起查。
    let mut min = [Coord::MAX; 3];
    let mut max = [Coord::MIN; 3];
    for mask in 0..8 {
        let corner = [0, 1, 2].map(|i| {
            let cell = if mask & (1 << i) == 0 { lo[i] } else { hi[i] };
            f64::from(cell) + 0.5
        });
        let [x, y, z] = pose.point_out(corner).map(|v| v.floor() as Coord);
        let c = BlockPos::new(x, y, z).chunk();
        for (i, v) in [c.x, c.y, c.z].into_iter().enumerate() {
            min[i] = min[i].min(v);
            max[i] = max[i].max(v);
        }
    }
    // 空间过于稀疏，或包围盒内有禁区时，只检查实际存在的钢板。
    let mut budget = 512;
    for x in min[0]..=max[0] {
        for y in min[1]..=max[1] {
            for z in min[2]..=max[2] {
                if budget == 0 || !grants.can_edit_player(player, ChunkPos::new(x, y, z)) {
                    return plates()
                        .into_iter()
                        .all(|p| gun_hit_point(grants, pose, p, player).is_some());
                }
                budget -= 1;
            }
        }
    }
    true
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
        .can_edit_player(player, BlockPos::new(x, y, z).chunk())
        .then_some(at)
}

impl AuthorityState {
    /// 断开的格子保留局部坐标，齐射的后续命中只能随原船的碎片迁移。
    pub(super) fn follow_gun_splits(&mut self, out: &Outcome) {
        let decks = &mut self.dim.decks;
        decks.guns.salvo.follow(out, &decks.spaces, |old, key| {
            super::cargo::elders(&out.split, key).any(|k| k == old)
        });
    }

    pub(in crate::authority) fn queue_plate(
        &mut self,
        fragments: &[SpaceKey],
        p: BlockPos,
        impact: ShellImpact,
        shooter: Shooter,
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
        let Some(pose) = yard.fleet.pose(key) else {
            return;
        };
        let allowed = match shooter {
            Shooter::Player(player) => gun_hit_point(&self.grants, &pose, p, player).is_some(),
            Shooter::Enemy(_) => true,
        };
        if allowed {
            self.decks.guns.salvo.queue(key, p, impact, shooter);
        }
    }

    /// 在车队实际推进前重验目标和权限。两拍间增补的钢板也要计入传力范围。
    pub(super) fn land_gun_hits(&mut self, now: u64) {
        let step = now.saturating_mul(mw_fleet::PHYSICS_HZ) / 1000;
        if self
            .decks
            .yard
            .as_ref()
            .is_none_or(|yard| step <= yard.fleet.steps())
        {
            return;
        }
        for (key, p, impact, shooter) in self.decks.guns.salvo.resume(step) {
            self.strike_plate(key, p, impact, shooter);
        }
    }

    fn strike_plate(&mut self, key: SpaceKey, p: BlockPos, impact: ShellImpact, shooter: Shooter) {
        let Some(yard) = &self.decks.yard else {
            return;
        };
        let (Some(pose), Some(space)) = (yard.fleet.pose(key), self.decks.spaces.get(key)) else {
            return;
        };
        if yard.catalog.hull_plate(space.get(p)).is_none() {
            return;
        }
        if let Shooter::Player(player) = shooter {
            if gun_hit_point(&self.grants, &pose, p, player).is_none() {
                return;
            }
            let Some(bounds) = yard.fleet.bounds(key) else {
                return;
            };
            if !armor_allowed(&self.grants, player, &pose, bounds, || {
                space
                    .cells()
                    .into_iter()
                    .filter_map(|(p, b)| yard.catalog.hull_plate(b).map(|_| p))
            }) {
                return;
            }
        }
        if let Some(yard) = &mut self.decks.yard {
            // 射线已在附着空间内，车头旋转只在车队做一次。冻结时也不直接挖掉钢板。
            yard.fleet.shell(key, impact);
        }
    }

    pub(in crate::authority) fn break_hull(
        &mut self,
        fragments: &mut Vec<SpaceKey>,
        cells: &[BlockPos],
        shooter: Shooter,
    ) -> Result<()> {
        let wrecks = self.wreck_candidates(false);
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
            let at = match shooter {
                Shooter::Player(player) => {
                    let Some(at) = gun_hit_point(&self.grants, &pose, p, player) else {
                        continue;
                    };
                    at
                }
                Shooter::Enemy(_) => pose.point_out([p.x, p.y, p.z].map(|v| v as f64 + 0.5)),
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
        self.stage_destroyed_wrecks(wrecks);
        let drops = self.gone_space_drops_payload(&out.gone, &pre);
        self.settle_with_drops(None, &ChunkEdits::new(), &out, drops)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_read_only_plates_must_not_take_damage() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("access.txt");
        let ticket = "12".repeat(32);
        std::fs::write(
            &path,
            format!("revision 1\n{ticket} 7 1 0 0 0\nregion 7 read 1 0 0 1 0 0\n"),
        )
        .unwrap();
        let (_, grants) = AuthorityGrants::from_access_file(&path).unwrap();
        let player = PlayerId(7);
        grants.set_view_radius([3, 2]);
        grants.track_position(player, [0.; 3]);
        let own = BlockPos::new(15, 0, 0);
        let other = BlockPos::new(16, 0, 0);
        assert!(grants.allowed(player, other.chunk()));
        assert!(gun_hit_point(&grants, &Pose::REST, own, player).is_some());
        assert!(gun_hit_point(&grants, &Pose::REST, other, player).is_none());
        let bounds = ([15, 0, 0], [16, 0, 0]);
        assert!(!armor_allowed(
            &grants,
            player,
            &Pose::REST,
            bounds,
            || vec![own, other]
        ));
        assert!(armor_allowed(
            &grants,
            player,
            &Pose::REST,
            bounds,
            || vec![own]
        ));
    }

    #[test]
    fn damage_may_not_travel_across_a_grant_boundary() {
        let pose = Pose {
            at: [-1., 0., 0.],
            ..Pose::REST
        };
        let hit = BlockPos::new(0, 0, 0);
        let neighbor = hit.offset([1, 0, 0]);
        let player = PlayerId(7);
        let mut grants = AuthorityGrants::new();
        grants
            .grant([1; 32], player, 1, BlockPos::new(-1, 0, 0).chunk())
            .unwrap();
        let bounds = ([0; 3], [1, 0, 0]);
        assert!(gun_hit_point(&grants, &pose, hit, player).is_some());
        assert!(gun_hit_point(&grants, &pose, neighbor, player).is_none());
        assert!(!armor_allowed(&grants, player, &pose, bounds, || vec![
            hit, neighbor
        ]));
        // 邻区只有木板时不应阻止装甲命中。木板破拆另行鉴权。
        assert!(armor_allowed(&grants, player, &pose, bounds, || vec![hit]));
        grants.grant([1; 32], player, 1, hit.chunk()).unwrap();
        assert!(armor_allowed(
            &grants,
            player,
            &pose,
            bounds,
            || -> Vec<BlockPos> { panic!("完整授权时不应扫船") }
        ));
    }

    #[test]
    fn grants_at_both_ends_do_not_authorize_the_middle() {
        let mut grants = AuthorityGrants::new();
        let player = PlayerId(7);
        for x in [0, 2] {
            grants
                .grant([1; 32], player, 1, ChunkPos::new(x, 0, 0))
                .unwrap();
        }
        let at = |x| BlockPos::new(x, 0, 0);
        assert!(!armor_allowed(
            &grants,
            player,
            &Pose::REST,
            ([0; 3], [32, 0, 0]),
            || vec![at(0), at(16), at(32)]
        ));
    }
}
