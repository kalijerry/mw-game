//! 光追全局光照的装卸：高档和最高档按设置装上，别的档撤掉，标准档用格子里的天光。体素网格由 [`crate::voxel_grid`] 送进渲染器。

use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_radiance::{Detail, Radiance, ID};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Off,
    On(Detail),
    /// 装不上，换档或重开世界前不再试。
    Failed,
}

#[derive(Clone, Copy)]
enum Want {
    Off,
    /// 按光影档位定多细。
    Tier,
    Exactly(Detail),
}

/// 这一档算多细，`None` 是不算。
fn usual(tier: Tier) -> Option<Detail> {
    let top = Detail::default();
    match tier {
        Tier::Top => Some(top),
        Tier::High => Some(Detail {
            rays: top.rays / 3,
            steps: 64,
            ..top
        }),
        _ => None,
    }
}

/// F3+J 的临时开关，只管这一次游玩，不写进设置。
#[derive(Clone, Copy)]
struct Flip {
    /// 和设置反着来。
    now: bool,
    /// 刚按过，还没告诉玩家。
    asked: bool,
}

thread_local! {
    static STATE: Cell<State> = const { Cell::new(State::Off) };
    static FLIP: Cell<Flip> = const { Cell::new(Flip { now: false, asked: false }) };
    static WANT: Cell<Want> = const { Cell::new(Want::Tier) };
}

/// 要不要，细致程度按光影档位。下一次 [`sync`] 生效。
pub fn set(on: bool) {
    WANT.set(if on { Want::Tier } else { Want::Off });
}

/// 指定算多细，`None` 关掉。截图比较用。
pub fn fix(want: Option<Detail>) {
    WANT.set(want.map_or(Want::Off, Want::Exactly));
}

/// 临时开关一次。
pub fn flip() {
    let now = !FLIP.get().now;
    FLIP.set(Flip { now, asked: true });
}

/// 离开世界，忘掉临时开关。
pub fn forget_flip() {
    FLIP.set(Flip {
        now: false,
        asked: false,
    });
}

/// 刚按过开关时给出要显示的语言包键。
pub fn take_notice(gpu: &mut Renderer, setting: bool) -> Option<&'static str> {
    let Flip { now, asked } = FLIP.get();
    FLIP.set(Flip { now, asked: false });
    let top = gpu
        .voxels()
        .is_some_and(|(v, _)| v.layered() && usual(v.tier()).is_some());
    asked.then_some(match (top, setting != now) {
        (false, _) => "desk.global_light.no_top",
        (true, true) => "desk.global_light.on",
        (true, false) => "desk.global_light.off",
    })
}

/// 重建渲染器后从头来。
pub fn reset(gpu: &mut Renderer) {
    gpu.remove_scene_effect(ID);
    STATE.set(State::Off);
}

/// 每帧画之前调用，已经合适时什么也不做。
pub fn sync(gpu: &mut Renderer) {
    let shown = gpu.voxels().filter(|(v, _)| v.layered());
    let want = shown.and_then(|(v, _)| match (WANT.get(), FLIP.get().now) {
        (Want::Off, false) | (Want::Tier | Want::Exactly(_), true) => None,
        (Want::Exactly(detail), false) => Some(detail),
        (Want::Tier, false) | (Want::Off, true) => usual(v.tier()),
    });
    match (STATE.get(), want) {
        (State::Off, None) => {}
        (_, None) => reset(gpu),
        (State::Failed, Some(_)) => {}
        (State::On(now), Some(want)) if now == want => {}
        (_, Some(want)) => {
            let make = |device: &_| Box::new(Radiance::new(device, want)) as _;
            STATE.set(match gpu.set_scene_effect(ID, make) {
                Ok(()) => State::On(want),
                Err(why) => {
                    eprintln!("全局光照用不了：{why}");
                    State::Failed
                }
            });
        }
    }
}
