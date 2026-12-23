//! 从外层落到哪块甲板上，以及从甲板上落回主世界。
use crate::body::Build;
use crate::stage::{Deck, Frame, Stage};
use glam::DVec3;
use mw_player::collide::{floor_below, supported, Aabb};
use mw_space::Mover;
use mw_space_store::SpaceKey;
use mw_space_walk::floor_between;

/// 脚在甲板上方这么近就开始按那块甲板算，格。悬空时跟着谁算结果都一样，早一点不要紧。
const NEAR: f64 = 1.2;
/// 落脚后离开台面的一丝空隙，格。
const SKIN: f64 = 0.002;

/// 外层的 `m` 从 `last` 走到现在，落到了哪个空间。速度只换表示方法，竖直方向被台面挡住。
pub(crate) fn onto_deck(
    m: Mover,
    last: [f64; 3],
    build: Build,
    stage: &Stage<'_>,
    frames: &[Frame],
    except: Option<SpaceKey>,
) -> Option<(SpaceKey, Mover)> {
    let hull = Aabb::from_feet(DVec3::from(m.at), build.radius, build.height);
    let mut grounded = None;
    let decks = stage.decks.iter().zip(frames);
    for (deck, frame) in decks.filter(|(d, _)| Some(d.key) != except) {
        let mut inner = deck.placed.enter(m);
        if !deck.holds(inner.at) || inner.velocity[1] > 0.05 {
            continue;
        }
        let from = deck.placed.grid.near(frame.from.point_in(last), inner.at);
        if let Some(feet) = floor_between(deck.view, from, inner.at) {
            inner.at = [feet[0], feet[1] + SKIN, feet[2]];
            inner.velocity[1] = 0.0;
            return Some((deck.key, inner));
        }
        if hovering(deck, inner.at)
            && !*grounded.get_or_insert_with(|| supported(stage.world, &hull, 0.02))
        {
            return Some((deck.key, inner));
        }
    }
    None
}

fn hovering(deck: &Deck<'_>, at: [f64; 3]) -> bool {
    let top = floor_below(deck.view, DVec3::from(at), 2);
    top.is_some_and(|top| (0.0..=NEAR).contains(&(at[1] - top)))
}

/// 外层的 `m` 从 `last` 走到现在，踩到了主世界的哪里。
pub(crate) fn onto_ground(m: Mover, last: [f64; 3], stage: &Stage<'_>) -> Option<Mover> {
    if m.velocity[1] > 0.0 {
        return None;
    }
    let feet = floor_between(stage.world, last, m.at)?;
    Some(Mover {
        at: [feet[0], feet[1] + SKIN, feet[2]],
        velocity: [m.velocity[0], 0.0, m.velocity[2]],
    })
}
