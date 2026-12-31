//! 远端纯底座生态元数据投影：幼体缩放、停长冻结、剪毛/毛色、命名牌与拴绳状态。

use mw_runtime::ActorSpec;
use mw_world::Coord;
use std::collections::BTreeMap;

/// 远端同步的拴绳目标。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteEcoLeash {
    /// 由指定玩家编号牵引。
    Holder(u64),
    /// 拴系在指定 64 位 [`Coord`] 栅栏坐标。
    Fence([Coord; 3]),
}

/// 单只纯底座生态生物的客户端只读元数据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteEcoMeta {
    /// 是否处于幼体阶段（为真时渲染与碰撞均按幼体半尺寸缩放）。
    pub is_baby: bool,
    /// 是否已被停长金花永久冻结成长。
    pub growth_frozen: bool,
    /// 绵羊是否已被剪毛。
    pub sheared: bool,
    /// 绵羊 16 色毛色编号（0..=15）。
    pub wool_color: u8,
    /// 命名牌名称。
    pub name_tag: Option<String>,
    /// 拴绳关系。
    pub leash: Option<RemoteEcoLeash>,
}

/// 与服务端 `ecology::rules::baby_spec` 对齐的幼体半尺寸推导。
pub(crate) fn baby_dimensions(adult: ActorSpec) -> (i32, i32) {
    (
        (adult.half_width_mm / 2).max(150),
        (adult.height_mm / 2).max(300),
    )
}

impl crate::VoxelGame {
    /// 安装服务端 `MWE1/E` 返回的纯底座生态生物元数据表，并立即更新已缓存实例的幼体尺寸。
    pub fn note_remote_ecology(&mut self, entries: impl IntoIterator<Item = (u64, RemoteEcoMeta)>) {
        let Some(state) = &mut self.remote_life else {
            return;
        };
        let next: BTreeMap<u64, RemoteEcoMeta> = entries.into_iter().collect();
        state.eco_meta = next;
        for m in &mut state.motions {
            let Some(rec) = state.records.get(&m.id) else {
                continue;
            };
            let Some(spec) = self.dim.actors.spec(rec.kind) else {
                continue;
            };
            let (hw, h) = if state.eco_meta.get(&m.id).is_some_and(|e| e.is_baby) {
                baby_dimensions(spec)
            } else {
                (spec.half_width_mm, spec.height_mm)
            };
            m.half_width_mm = hw;
            m.height_mm = h;
        }
    }

    /// 读取远端生态生物的元数据快照。
    pub fn remote_actor_eco(&self, actor_id: u64) -> Option<&RemoteEcoMeta> {
        self.remote_life.as_ref()?.eco_meta.get(&actor_id)
    }

    /// 远端生物当前是否处于幼体阶段。
    pub fn remote_is_baby(&self, actor_id: u64) -> bool {
        self.remote_actor_eco(actor_id)
            .is_some_and(|eco| eco.is_baby)
    }

    /// 远端生物佩戴的命名牌文本。
    pub fn remote_name_tag(&self, actor_id: u64) -> Option<&str> {
        self.remote_actor_eco(actor_id)?.name_tag.as_deref()
    }

    /// 远端生物当前的拴绳绑定目标。
    pub fn remote_leash(&self, actor_id: u64) -> Option<RemoteEcoLeash> {
        self.remote_actor_eco(actor_id)?.leash
    }

    /// 指定 64 位 [`Coord`] 栅栏坐标上是否拴有至少一只远端生物。
    pub(crate) fn remote_fence_has_leash(&self, fence: [Coord; 3]) -> bool {
        self.remote_life.as_ref().is_some_and(|state| {
            state
                .eco_meta
                .values()
                .any(|e| e.leash == Some(RemoteEcoLeash::Fence(fence)))
        })
    }

    /// 当前是否有任意远端生物处于玩家牵引状态。
    pub(crate) fn remote_holds_any_leash(&self) -> bool {
        self.remote_life.as_ref().is_some_and(|state| {
            state
                .eco_meta
                .values()
                .any(|e| matches!(e.leash, Some(RemoteEcoLeash::Holder(_))))
        })
    }

    /// 手持拴绳/空手右键栅栏处理拴系解开，或手持雪球/鸡蛋右键投掷。
    pub(crate) fn pick_remote_ecology_use(
        &mut self,
        use_pressed: bool,
        action: Option<mw_player::UseAction>,
        survival: Option<&crate::survival::Survival<'_>>,
    ) -> bool {
        use crate::remote::RemoteCmd;
        use mw_world::{BlockPos, BlockRegistry};
        if !use_pressed {
            return false;
        }
        let key = survival
            .and_then(|s| Some(s.items.get(s.inv.held()?.item).key.as_str()))
            .map(|k| k.strip_prefix("base:").unwrap_or(k));
        if let Some(mw_player::UseAction::Use(c)) = action {
            let at = BlockPos::new(c.x, c.y, c.z);
            let pos = [at.x, at.y, at.z];
            let is_fence = self
                .block(at)
                .and_then(|id| self.registry.def(id))
                .is_some_and(|d| d.name == "base:fence_wood");
            if is_fence
                && (key == Some("leash")
                    || self.remote_holds_any_leash()
                    || (key.is_none() && self.remote_fence_has_leash(pos)))
            {
                self.push_remote_use(RemoteCmd::ToolUse { pos });
                return true;
            }
        }
        if matches!(key, Some("snowball" | "egg")) {
            let pos = match action {
                Some(mw_player::UseAction::Use(c)) => c.to_array(),
                _ => mw_player::cell_at(self.player.body.pos).to_array(),
            };
            self.push_remote_use(RemoteCmd::ToolUse { pos });
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::tests::remote;
    use crate::remote_deaths::RemoteActor;
    use mw_world::environment::Environment;
    use mw_world::ChunkPos;

    #[test]
    fn remote_ecology_scales_babies_and_tracks_name_tag_and_leash() {
        let mut game = remote();
        let fence: [Coord; 3] = [1_000_000_000_005, 64, -2_000_000_000_005];
        let sheep = RemoteActor {
            id: 77,
            kind: "base:meadow_sheep".to_owned(),
            pos_mm: [500, 1_000, 500],
            vel_mm_s: [0, 0, 0],
            yaw_mdeg: 0,
            hurt_seq: 0,
            down: false,
        };
        game.apply_remote_wildlife(1, 1, Environment::new(24_000).unwrap(), [sheep]);
        let adult = game
            .remote_life
            .as_ref()
            .unwrap()
            .instances(1.0, |_| true)
            .pop()
            .unwrap();
        assert!((adult.half_width - 0.45).abs() < 1e-5);
        assert!((adult.height - 1.25).abs() < 1e-5);

        game.note_remote_ecology([(
            77,
            RemoteEcoMeta {
                is_baby: true,
                growth_frozen: true,
                sheared: false,
                wool_color: 15,
                name_tag: Some("小粉".to_owned()),
                leash: Some(RemoteEcoLeash::Fence(fence)),
            },
        )]);
        let baby = game
            .remote_life
            .as_ref()
            .unwrap()
            .instances(1.0, |_| true)
            .pop()
            .unwrap();
        assert!((baby.half_width - 0.225).abs() < 1e-5);
        assert!((baby.height - 0.625).abs() < 1e-5);
        assert!(game.remote_is_baby(77));
        assert_eq!(game.remote_name_tag(77), Some("小粉"));
        assert_eq!(game.remote_leash(77), Some(RemoteEcoLeash::Fence(fence)));
        assert!(game.remote_fence_has_leash(fence));

        game.revoke_remote_scene(ChunkPos::new(0, 0, 0));
        assert!(game.remote_actor_eco(77).is_none());
        assert!(!game.remote_fence_has_leash(fence));
    }
}
