//! 靠近玩家身体的掉落自动变成拾取请求。

use super::{Action, Req, Tag};
use crate::production::Frame;
use crate::spaces::DeckFeet;
use glam::Vec3;
use mw_mod_drops::{DropsSystem, ItemDrop};

/// 身体中心到掉落的拾取半径，米。与 `mw-drops` 默认的 `pickup_radius` 一致。
const PICKUP_RADIUS: f32 = 0.5;
/// 身体中心在眼睛下方多少米。
const BODY_BELOW_EYE: f32 = 0.7;

/// 玩家此刻够得着哪些掉落物：主世界的，和脚下那座环上的。
pub(crate) struct Reach {
    body: Vec3,
    decks: Vec<DeckFeet>,
}

impl Reach {
    pub fn of(f: &Frame<'_>) -> Self {
        Self {
            body: f.eye - Vec3::Y * BODY_BELOW_EYE,
            decks: f.decks.clone(),
        }
    }

    /// 身体中心在 `drop` 所在坐标里的位置，够不着那里时为 `None`。
    pub fn body(&self, drop: &ItemDrop) -> Option<[f32; 3]> {
        let Some(space) = drop.space else {
            return Some(self.body.to_array());
        };
        let deck = self.decks.iter().find(|d| d.key.0 == space)?;
        let up = mw_player::PlayerConfig::default().eye_height - BODY_BELOW_EYE;
        let [x, y, z] = deck.near_point(drop.pos.map(f64::from)).map(|v| v as f32);
        Some([x, y + up, z])
    }
}

/// 冷却已过且在拾取半径内的掉落，按编号升序各给一条拾取请求。
pub(crate) fn scan(drops: &DropsSystem, reach: &Reach) -> Vec<Req> {
    let close = |d: &&ItemDrop| {
        let body = reach.body(d).map(Vec3::from);
        d.delay <= 0.0 && body.is_some_and(|b| b.distance(Vec3::from(d.pos)) <= PICKUP_RADIUS)
    };
    let mut ids: Vec<u64> = drops.iter().filter(close).map(|d| d.id).collect();
    ids.sort_unstable();
    ids.into_iter()
        .map(|drop_id| Req {
            action: Action::Pickup { drop_id },
            tag: Tag::Auto,
        })
        .collect()
}
