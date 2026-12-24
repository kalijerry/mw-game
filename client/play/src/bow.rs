//! 拿着弓或弩时的右键：弓按住拉弦、松开射出；弩按住上弦，之后点一下射出。
//! 这里只管本机的操作和弹药，箭怎么飞由战斗宿主决定。

use crate::game::VoxelGame;
use crate::game_interact::StepFrameEnv;
use crate::survival::{Mode, Survival};
use mw_mod_combat::host::{
    arrow_of, launcher_of, ArrowTier, Launcher, ARROW_ITEMS, BOW_DRAW_MS, BOW_MIN_DRAW_MS,
    CROSSBOW_LOAD_MS,
};
use mw_player::FrameInput;
use mw_world::Coord;

/// 一次出手的全部输入。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShotRequest {
    /// 弓还是弩。
    pub launcher: Launcher,
    /// 箭的材料档。
    pub tier: ArrowTier,
    /// 弓拉了多久或弩上了多久弦（毫秒）。
    pub held_ms: u64,
    /// 出手点（毫米）。
    pub eye_mm: [Coord; 3],
    /// 方向，任意长度。
    pub dir: [i64; 3],
}

/// 拉弦和上弦的进度。
#[derive(Default)]
pub(crate) struct BowHost {
    drawn_ms: u64,
    drawing: Option<usize>,
    /// 手里这件拉满要多久。
    full_ms: u64,
    /// 上好弦的弩在哪一格。
    loaded: Option<usize>,
}

/// 这一帧的结果。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Pull {
    Nothing,
    /// 弩刚上好弦。
    Loaded,
    /// 出手。
    Fire(Launcher, u64),
    /// 弓没拉够就松了手，射不出去。
    Short,
}

impl BowHost {
    /// 拉弦或上弦到几成；上好弦的弩算满。
    pub(crate) fn progress(&self) -> f32 {
        if self.loaded.is_some() && self.loaded == self.drawing {
            return 1.;
        }
        (self.drawn_ms as f32 / self.full_ms.max(1) as f32).min(1.)
    }

    /// `held` 是手里发射器所在的格和种类。
    pub(crate) fn update(
        &mut self,
        held: Option<(usize, Launcher)>,
        use_held: bool,
        use_pressed: bool,
        ms: u64,
    ) -> Pull {
        let Some((slot, launcher)) = held else {
            self.drawn_ms = 0;
            self.drawing = None;
            return Pull::Nothing;
        };
        self.full_ms = match launcher {
            Launcher::Bow => BOW_DRAW_MS,
            Launcher::Crossbow => CROSSBOW_LOAD_MS,
        };
        if self.drawing != Some(slot) {
            self.drawn_ms = 0;
            self.drawing = Some(slot);
        }
        if launcher == Launcher::Crossbow && self.loaded == Some(slot) {
            if use_pressed {
                self.loaded = None;
                self.drawn_ms = 0;
                return Pull::Fire(launcher, CROSSBOW_LOAD_MS);
            }
            return Pull::Nothing;
        }
        if use_held {
            self.drawn_ms = self.drawn_ms.saturating_add(ms);
            if launcher == Launcher::Crossbow && self.drawn_ms >= CROSSBOW_LOAD_MS {
                self.loaded = Some(slot);
                self.drawn_ms = 0;
                return Pull::Loaded;
            }
            return Pull::Nothing;
        }
        let drawn = std::mem::take(&mut self.drawn_ms);
        if launcher == Launcher::Bow && drawn > 0 {
            return if drawn < BOW_MIN_DRAW_MS {
                Pull::Short
            } else {
                Pull::Fire(launcher, drawn)
            };
        }
        Pull::Nothing
    }
}

/// 背包里最好的箭在哪一格。
fn best_arrow(s: &Survival<'_>) -> Option<(usize, ArrowTier)> {
    ARROW_ITEMS.iter().find_map(|&(_, tier)| {
        (0..s.inv.inv.len())
            .find(|&i| {
                s.inv
                    .inv
                    .get(i)
                    .is_some_and(|h| arrow_of(&s.items.get(h.item).key) == Some(tier))
            })
            .map(|i| (i, tier))
    })
}

/// 射一次，手里的弓弩磨损一点，用完就坏掉。
fn wear_launcher(s: &mut Survival<'_>, notices: &mut Vec<String>) {
    let Some(held) = s.inv.held().filter(|_| s.mode == Mode::Survival) else {
        return;
    };
    match s.items.damage_tool(held, 1) {
        Some(worn) => s.inv.inv.set(s.inv.selected, Some(worn)),
        None => {
            s.inv.inv.set(s.inv.selected, None);
            let name = crate::i18n::item_def_name(s.items.get(held.item));
            notices.push(crate::i18n::tr_args("play.tool.broken", &[("name", &name)]));
        }
    }
}

/// 一次出手和要扣的箭；创造模式不扣。
pub(crate) struct Order {
    pub(crate) launcher: Launcher,
    pub(crate) held_ms: u64,
    pub(crate) tier: ArrowTier,
    pub(crate) ammo: Option<usize>,
}

impl VoxelGame {
    /// 玩家移动之前调：拿着弓弩时右键归它用，不再放方块或开窗。
    pub(crate) fn tick_bow(
        &mut self,
        input: &mut FrameInput,
        survival: Option<&Survival<'_>>,
        ms: u32,
        notices: &mut Vec<String>,
    ) -> Option<Order> {
        let held = survival.and_then(|s| {
            let key = &s.items.get(s.inv.held()?.item).key;
            Some((s.inv.selected, launcher_of(key)?))
        });
        let pull = self
            .life
            .bow
            .update(held, input.use_held, input.use_pressed, u64::from(ms));
        held?;
        if input.use_held || input.use_pressed {
            input.use_held = false;
            input.use_pressed = false;
            input.movement.sprint = false;
            input.sprint_pressed = false;
        }
        match pull {
            Pull::Nothing => None,
            Pull::Short => {
                notices.push(crate::i18n::tr("play.combat.bow_short"));
                None
            }
            Pull::Loaded => {
                notices.push(crate::i18n::tr("play.combat.crossbow_loaded"));
                None
            }
            Pull::Fire(launcher, held_ms) => {
                let s = survival?;
                let found = best_arrow(s);
                let creative = s.mode == Mode::Creative;
                if found.is_none() && !creative {
                    notices.push(crate::i18n::tr("play.combat.no_arrows"));
                    return None;
                }
                Some(Order {
                    launcher,
                    held_ms,
                    tier: found.map_or(ArrowTier::Flint, |f| f.1),
                    ammo: found.filter(|_| !creative).map(|f| f.0),
                })
            }
        }
    }

    /// 单机：交给战斗包，射出去了才扣箭。
    pub(crate) fn shoot_local(
        &mut self,
        order: Order,
        mut survival: Option<&mut Survival<'_>>,
        fx: &mut StepFrameEnv<'_>,
    ) {
        let request = self.shot_request(&order);
        let mut io = fx.io(survival.as_deref_mut());
        if !self.dispatch_shoot(&request, &mut io) {
            return;
        }
        if let Some(s) = survival {
            if let Some(slot) = order.ammo {
                s.inv.inv.take_from(slot, 1);
            }
            wear_launcher(s, fx.notices);
        }
    }

    /// 联机：发给服务端，扣箭和飞行都在那边。
    pub(crate) fn shoot_remote(&mut self, order: &Order) {
        let shot = self.shot_request(order);
        let dir = shot.dir.map(|v| v as i32);
        let held_ms = u32::try_from(shot.held_ms).unwrap_or(u32::MAX);
        self.push_remote_use(crate::remote::RemoteCmd::Shoot { dir, held_ms });
    }

    /// 从玩家眼睛沿视线射出。
    pub(crate) fn shot_request(&self, order: &Order) -> ShotRequest {
        // 蹲、趴时眼睛低下去，箭也从准星所在的高度出。
        let eye = self.player.body.eye();
        let dir = self.player.look.direction();
        ShotRequest {
            launcher: order.launcher,
            tier: order.tier,
            held_ms: order.held_ms,
            eye_mm: eye.to_array().map(|v| (v * 1_000.0).round() as Coord),
            dir: dir
                .to_array()
                .map(|v| (f64::from(v) * 1_000.0).round() as i64),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bow_fires_on_release() {
        let mut bow = BowHost::default();
        let held = Some((0, Launcher::Bow));
        assert_eq!(bow.update(held, true, true, 600), Pull::Nothing);
        assert_eq!(bow.update(held, true, false, 600), Pull::Nothing);
        assert_eq!(
            bow.update(held, false, false, 16),
            Pull::Fire(Launcher::Bow, 1_200)
        );
        assert_eq!(bow.update(held, false, false, 16), Pull::Nothing);
    }

    #[test]
    fn a_crossbow_loads_first_and_fires_on_a_later_click() {
        let mut bow = BowHost::default();
        let held = Some((2, Launcher::Crossbow));
        assert_eq!(bow.update(held, true, true, 1_000), Pull::Nothing);
        assert_eq!(bow.update(held, true, false, 300), Pull::Loaded);
        assert_eq!(bow.update(held, false, false, 16), Pull::Nothing);
        assert_eq!(
            bow.update(held, true, true, 16),
            Pull::Fire(Launcher::Crossbow, CROSSBOW_LOAD_MS)
        );
    }

    #[test]
    fn switching_slots_drops_the_draw() {
        let mut bow = BowHost::default();
        assert_eq!(
            bow.update(Some((0, Launcher::Bow)), true, true, 900),
            Pull::Nothing
        );
        assert_eq!(bow.update(None, true, false, 16), Pull::Nothing);
        assert_eq!(
            bow.update(Some((0, Launcher::Bow)), false, false, 16),
            Pull::Nothing
        );
    }
}
