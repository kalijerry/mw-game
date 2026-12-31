//! 联机近战：沿视线挑出射程内最近的敌怪，交给宿主发 Attack 命令。
//!
//! 选目标的规则与单机一致（同一射程、冷却，且方块更近时不攻击）。本机不预测生命，
//! 伤害、击杀与掉落都以服务端回来的生物与掉落同步为准。

use super::RemoteCmd;

/// 近战两次挥击的冷却（毫秒）。
pub(crate) const MELEE_COOLDOWN_MS: u64 = 400;
use crate::VoxelGame;
use mw_player::{FrameInput, FrameOutput as PlayerOutput};

/// 工作犬：可喂食，挨打只倒下。
const HOUND_KIND: &str = "base:fauna_work_hound";

/// 畜牧照料可交互的牲畜种类与工具物品键。
const LIVESTOCK_KINDS: [&str; 3] = [
    "base:animal_dairy",
    "base:animal_fowl",
    "base:animal_fleece",
];
const TEND_ITEMS: [&str; 3] = ["bucket", "shears", "fodder"];
const BASE_PASSIVE_KINDS: [&str; 4] = [
    "base:meadow_cow",
    "base:meadow_sheep",
    "base:ridge_boar",
    "base:farm_fowl",
];
const BASE_TEND_ITEMS: [&str; 16] = [
    "bucket",
    "shears",
    "stasis_bloom",
    "name_tag",
    "leash",
    "wheat_bundle",
    "root_tuber",
    "sweet_berry",
    "grain_seed",
    "berry",
    "produce_wheat",
    "wheat",
    "produce_carrot",
    "produce_potato",
    "seed_wheat",
    "wheat_seed",
];

/// 可近战的生物种类：战斗包敌怪、畜牧包牲畜、纯底座生态生物与底座主线敌怪/首领；野生动物与工作犬按 `base:fauna_` 前缀认。
const TARGET_KINDS: [&str; 18] = [
    "base:animal_dairy",
    "base:animal_fowl",
    "base:animal_fleece",
    "base:bone_archer",
    "base:farm_fowl",
    "base:meadow_cow",
    "base:meadow_sheep",
    "base:mob_wanderer",
    "base:mob_wanderer_ranged",
    "base:mob_shocker",
    "base:mob_blinker",
    "base:mob_crawler",
    "base:mob_glider",
    "base:night_stalker",
    "base:ridge_boar",
    "base:rift_sentinel",
    "base:sanctum_warden",
    "base:spark_burst",
];

impl VoxelGame {
    /// 每个远端帧调用：处理音符盒左键按下沿敲击，以及冷却走完且按住攻击时的近战选目标。
    pub(crate) fn pick_remote_attack(&mut self, input: &FrameInput, out: &PlayerOutput, dt: f32) {
        self.pick_remote_note_strike(input, out);
        let dt_ms = (dt.max(0.) * 1000.) as u64;
        self.attack_cooldown_ms = self.attack_cooldown_ms.saturating_sub(dt_ms);
        if !input.attack_held || self.attack_cooldown_ms > 0 {
            return;
        }
        let wanted = |k: &str| {
            TARGET_KINDS.contains(&k) || k.starts_with("base:fauna_") || self.custom_kind(k)
        };
        let Some(id) = self.aimed_actor(out, wanted) else {
            return;
        };
        let Some(edits) = self.remote_edits.as_mut() else {
            return;
        };
        edits.sync.attack = Some(id);
        self.predict_hurt_actor(id);
        self.attack_cooldown_ms = MELEE_COOLDOWN_MS;
    }

    /// 视线上最近、没被方块挡住且种类符合 `wanted` 的生物。
    fn aimed_actor(&self, out: &PlayerOutput, wanted: impl Fn(&str) -> bool) -> Option<u64> {
        let hit = self.hit_actor(
            out.camera.eye.to_array(),
            self.player.look.direction().to_array(),
            self.player.cfg.reach,
        )?;
        if out.target.is_some_and(|bt| bt.distance <= hit.distance) {
            return None;
        }
        let rec = self.remote_life.as_ref()?.records.get(&hit.id)?;
        let kind = self.dim.actors.kind_name(rec.kind)?;
        wanted(kind).then_some(hit.id)
    }

    /// 对自定义生物、手里拿着东西对工作犬、或手持桶/剪刀/饲料对牲畜按使用键：排一条对应命令。返回这次按键是否已有去处。
    pub(crate) fn pick_remote_feed(
        &mut self,
        input: &FrameInput,
        out: &PlayerOutput,
        held_key: Option<&str>,
    ) -> bool {
        if !input.use_pressed {
            return false;
        }
        // 自定义生物不看手里拿什么；照料命令在服务端先问包。
        if let Some(actor_id) = self.aimed_actor(out, |k| self.custom_kind(k)) {
            self.push_remote_use(RemoteCmd::TendAnimal { actor_id });
            return true;
        }
        let Some(key) = held_key else {
            return false;
        };
        if let Some(actor_id) = self.aimed_actor(out, |k| k == HOUND_KIND) {
            self.push_remote_use(RemoteCmd::FeedHound { actor_id });
            return true;
        }
        if TEND_ITEMS.contains(&key) {
            if let Some(actor_id) = self.aimed_actor(out, |k| LIVESTOCK_KINDS.contains(&k)) {
                self.push_remote_use(RemoteCmd::TendAnimal { actor_id });
                return true;
            }
        }
        let bare = key.strip_prefix("base:").unwrap_or(key);
        if BASE_TEND_ITEMS.contains(&bare) {
            if let Some(actor_id) = self.aimed_actor(out, |k| BASE_PASSIVE_KINDS.contains(&k)) {
                self.push_remote_use(RemoteCmd::TendAnimal { actor_id });
                return true;
            }
        }
        false
    }

    /// 命令指向生物时，本机此刻看到它的脚底位置（操作追踪用）。
    pub fn seen_target(&self, cmd: &RemoteCmd) -> Option<[f64; 3]> {
        let (RemoteCmd::Attack { actor_id, .. }
        | RemoteCmd::FeedHound { actor_id }
        | RemoteCmd::TendAnimal { actor_id }) = cmd
        else {
            return None;
        };
        Some(self.seen_actor(*actor_id)?.pos)
    }

    /// 取走本帧选中的攻击目标；没有则不发命令。
    pub fn remote_attack_cmd(&mut self) -> Option<RemoteCmd> {
        let id = self.remote_edits.as_mut()?.sync.attack.take()?;
        let seen = self
            .seen_actor(id)
            .map(|a| a.pos.map(|v| (v * 1_000.0) as mw_world::Coord));
        Some(RemoteCmd::Attack { actor_id: id, seen })
    }
}

#[cfg(all(test, feature = "combat"))]
mod tests;
