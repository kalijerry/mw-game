//! 光追全局光照的装卸：按「间接光」这一项的级别装上或撤掉，预设只有高档和最高档开，其余用格子里的天光。体素网格由 [`crate::voxel_grid`] 送进渲染器。

use mw_graphics::voxel::pack::Tier;
use mw_graphics::{caps, Renderer};
use mw_radiance::{Detail, Radiance, ID};
use mw_ui::settings::picture::{QualityItem, QualityLevel};
use mw_ui::settings::Settings;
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
    /// 按画质请求里的级别定多细。
    Tier,
    Exactly(Detail),
}

/// 这一级算多细，`None` 是不算。
fn detail(level: caps::Level) -> Option<Detail> {
    use caps::Level as L;
    let top = Detail::default();
    let less = |part, steps| Detail {
        rays: top.rays / part,
        steps,
        ..top
    };
    match level {
        L::Off => None,
        L::Low => Some(less(12, 48)),
        L::Medium => Some(less(6, 64)),
        L::High => Some(less(3, 64)),
        L::Top | L::Cinema => Some(top),
    }
}

/// 档位预设算多细。F3+J 在设置关着时照它打开。
fn usual(tier: Tier) -> Option<Detail> {
    let request = caps::Request::preset(tier);
    detail(request.level(caps::Item::IndirectLight))
}

/// 设置里要不要间接光：总开关开着，或这一项被单独打开。
pub fn wanted(settings: &Settings) -> bool {
    let own = settings.quality_level(QualityItem::IndirectLight);
    settings.global_light || own != QualityLevel::Off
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

/// 要不要，细致程度按画质请求。下一次 [`sync`] 生效。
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
    let top = wanted_detail(gpu, true).is_some();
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

/// 分层画法上开着时算多细；`restore` 为真时，关掉的也按档位预设给。
fn wanted_detail(gpu: &mut Renderer, restore: bool) -> Option<Detail> {
    let shown = gpu.voxels().filter(|(v, _)| v.layered());
    let tier = shown.map(|(v, _)| v.tier())?;
    let own = detail(gpu.quality_level(caps::Item::IndirectLight));
    own.or_else(|| usual(tier).filter(|_| restore))
}

/// 每帧画之前调用，已经合适时什么也不做。
pub fn sync(gpu: &mut Renderer) {
    let layered = gpu.voxels().is_some_and(|(v, _)| v.layered());
    let want = match (WANT.get(), FLIP.get().now) {
        _ if !layered => None,
        (Want::Off, false) | (Want::Tier | Want::Exactly(_), true) => None,
        (Want::Exactly(detail), false) => Some(detail),
        (Want::Tier, false) => wanted_detail(gpu, false),
        (Want::Off, true) => wanted_detail(gpu, true),
    };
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
