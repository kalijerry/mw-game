//! 敌对生物实心方块窒息推进（不入存档，仅依赖游戏时间）。
//!
//! 与玩家体征（`mw-vitals`）保持一致的节奏与确定性公式：
//! 头部检测盒刚进入实心不透明方块时立刻计一次伤害（预置一个完整间隔 500 ms），
//! 之后每满 500 ms 扣 1 点生命；离开方块后计时复位。同一段游戏时间无论如何切分步长，
//! 在公共时刻上的扣血次数与剩余生命完全一致。

use super::driver::{CombatHost, Strike};
use super::ground::Ground;
use mw_combat::{
    head_suffocates, MOB_EYE_Y_MM, MOB_HEAD_HALF_HEIGHT_MM, MOB_HEAD_HALF_WIDTH_MM,
    MOB_SUFFOCATE_DAMAGE, MOB_SUFFOCATE_INTERVAL_MS, MOB_SUFFOCATE_MAX_TICKS,
};
use mw_runtime::ActorPose;

/// 单只敌怪在本次窒息推进中的可观察结果，宿主据此触发红闪、死亡动画与掉落。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuffocationOutcome {
    /// 受到一次或多次窒息伤害但仍存活。
    Hurt {
        /// 敌怪编号。
        id: u64,
    },
    /// 因窒息倒下；宿主应播放死亡动画、移除生物并落战利品。
    Killed {
        /// 敌怪编号。
        id: u64,
        /// 倒下时的位姿（用于确定掉落位置）。
        pose: ActorPose,
        /// 骨头数量。
        loot: u32,
        /// 震荡粉数量（仅震荡者掉落）。
        powder: u32,
        /// 精英词缀数（非精英为 0）。
        affixes: u32,
    },
}

impl CombatHost {
    /// 推进全部活跃敌怪的实心方块窒息判定（纯游戏时间 `dt_ms`）。
    ///
    /// - 仅检查传入 `mobs` 中的敌怪（应在 AI / 击退更新位姿并移除自爆个体后调用）。
    /// - 不受近战无敌帧（`MELEE_INVULN_MS`）阻断，也不会触发近战无敌帧或击退。
    /// - 瞬移幼体受窒息扣血后会按既有受击逻辑登记瞬移，若无立足处则原地持续窒息至死。
    pub fn step_suffocation(
        &mut self,
        now_ms: u64,
        dt_ms: u64,
        mobs: &[(u64, ActorPose)],
        g: &dyn Ground,
    ) -> Vec<SuffocationOutcome> {
        let mut out = Vec::new();
        for &(id, pose) in mobs {
            let buried = head_suffocates(
                pose.pos_mm,
                MOB_HEAD_HALF_WIDTH_MM,
                MOB_EYE_Y_MM,
                MOB_HEAD_HALF_HEIGHT_MM,
                |c| g.suffocates(c),
            );
            if !buried {
                self.suffocate_ms.remove(&id);
                continue;
            }
            if dt_ms == 0 {
                continue;
            }
            let acc = self
                .suffocate_ms
                .entry(id)
                .or_insert(MOB_SUFFOCATE_INTERVAL_MS);
            let elapsed = acc.saturating_add(dt_ms);
            let ticks = (elapsed / MOB_SUFFOCATE_INTERVAL_MS).min(MOB_SUFFOCATE_MAX_TICKS);
            *acc = elapsed % MOB_SUFFOCATE_INTERVAL_MS;
            if ticks == 0 {
                continue;
            }
            let mut damaged = false;
            let mut killed = None;
            for _ in 0..ticks {
                match self.hurt(now_ms, id, &pose, MOB_SUFFOCATE_DAMAGE) {
                    Strike::Hit => damaged = true,
                    Strike::Killed {
                        loot,
                        powder,
                        affixes,
                    } => {
                        self.suffocate_ms.remove(&id);
                        self.kb.invuln_until.remove(&id);
                        self.kb.knocked.remove(&id);
                        killed = Some(SuffocationOutcome::Killed {
                            id,
                            pose,
                            loot,
                            powder,
                            affixes,
                        });
                        break;
                    }
                    Strike::Void | Strike::Immune => break,
                }
            }
            if let Some(kill) = killed {
                out.push(kill);
            } else if damaged {
                out.push(SuffocationOutcome::Hurt { id });
            }
        }
        out
    }
}
