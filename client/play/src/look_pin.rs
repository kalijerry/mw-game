//! F3+I 钉住目标探测与本地生物/掉落物信息读取。
//!
//! 与 [`crate::VoxelGame::look_aimed`] 使用相同的视线和最近命中规则。

use crate::dropped::item_def;
use crate::game::VoxelGame;
use crate::look_info::LookInfo;
use mw_player::{CellVec, Hit};

/// 准星当前指着的检查目标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AimTarget {
    /// 世界方块格。
    Block(CellVec),
    /// 生物或实体编号。
    Actor(u64),
    /// 掉落物编号。
    Drop(u64),
}

impl VoxelGame {
    /// 按准星视线挑出最近的方块、生物或掉落物，供 F3+I 钉住。
    pub fn aim_target(&self, hit: Option<Hit>) -> Option<AimTarget> {
        let (eye, way) = self.gaze();
        let (eye, dir) = (eye.to_array(), way.to_array());
        let aboard = self.aimed_space_block();
        let block_at = hit
            .map(|h| h.distance)
            .into_iter()
            .chain(aboard.map(|(_, d)| d))
            .reduce(f32::min);
        let limit = block_at.unwrap_or(self.player().cfg.reach);
        let actor = self.hit_actor(eye, dir, limit);
        let drop_limit = actor
            .as_ref()
            .map_or(block_at.unwrap_or(6.0), |a| a.distance);
        if let Some(drop_id) = self.hit_drop_id(eye, dir, drop_limit) {
            return Some(AimTarget::Drop(drop_id));
        }
        if let Some(a) = actor {
            return Some(AimTarget::Actor(a.id));
        }
        hit.map(|h| AimTarget::Block(h.cell))
    }

    /// 射线命中的最近掉落物编号。
    pub fn hit_drop_id(&self, eye: [f64; 3], dir: [f32; 3], reach: f32) -> Option<u64> {
        self.loose_items()
            .filter_map(|d| {
                let mut to: [f32; 3] = std::array::from_fn(|k| (d.pos[k] - eye[k]) as f32);
                to[1] += 0.15;
                let t = to[0] * dir[0] + to[1] * dir[1] + to[2] * dir[2];
                let off = (0..3)
                    .map(|k| (to[k] - dir[k] * t).powi(2))
                    .sum::<f32>()
                    .sqrt();
                (t > 0.0 && t <= reach && off <= 0.35).then_some((t, d.id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }

    /// 按编号读取生物的本地展开信息（不受准星移动影响）。
    pub fn look_actor_by_id(&self, id: u64) -> Option<LookInfo> {
        let rec = self.actor_record(id)?;
        let kind = self
            .actor_kind_table()
            .names()
            .get(rec.kind.0 as usize)
            .cloned()
            .unwrap_or_else(|| format!("kind:{}", rec.kind.0));
        let (title, rows) = self.actor_name_and_rows_pub(id, &kind);
        Some(crate::look_info::compose(title, None, &kind, rows, true))
    }

    /// 按编号读取掉落物的本地展开信息（不受准星移动影响）。
    pub fn look_drop_by_id(&self, id: u64) -> Option<LookInfo> {
        let d = self.loose_items().find(|item| item.id == id)?;
        let def = item_def(&self.dim.simulation.state().base.items, d.item)?;
        let key = if def.key.contains(':') {
            def.key.clone()
        } else {
            format!("base:{}", def.key)
        };
        let count_s = d.count.to_string();
        let despawn_s = (300.0 - d.age).max(0.0).round().to_string();
        let pickup = if d.delay > 0.0 {
            let secs = format!("{:.1}", d.delay);
            crate::i18n::tr_args("play.look.drop_pickup_wait", &[("secs", &secs)])
        } else {
            crate::i18n::tr("play.look.drop_pickup_ready")
        };
        let rows = vec![
            crate::look_extra::LookLine::brief(crate::i18n::tr_args(
                "play.look.drop_count",
                &[("count", &count_s)],
            )),
            crate::look_extra::LookLine::detail(crate::i18n::tr_args(
                "play.look.drop_despawn",
                &[("secs", &despawn_s)],
            )),
            crate::look_extra::LookLine::detail(pickup),
        ];
        Some(crate::look_info::compose(
            crate::i18n::item_def_name(def),
            Some(d.item),
            &key,
            rows,
            true,
        ))
    }
}
