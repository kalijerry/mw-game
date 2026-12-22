//! 掉落物脚下的地在服务端的样子，以及大环上的掉落物怎么发、怎么捡、从环上往哪丢。
//!
//! 掉落物在世界底座里推进，那里借不到地形和环，所以每次推进前先抄下每堆周围的几格，
//! 规则见 `mw-space-drops`，和单机同一份。
use super::yard::Land;
use super::{near, Decks};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_mod_drops::{Boarding, DropView, DropsSnapshot, Field, DROPS_ID};
use mw_session::PlayerId;
use mw_space_drops::{Deck, Gathered, Ground};
use mw_space_store::SpaceKey;
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard};

/// 眼睛离脚底多高。
const EYE: f32 = 1.62;

/// 掉落域和宿主共用的一份地面，宿主写、掉落域读。
#[derive(Default)]
pub(in crate::authority) struct DropGround(RwLock<Gathered>);

impl DropGround {
    fn read(&self) -> RwLockReadGuard<'_, Gathered> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn lay(&self, next: Gathered) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = next;
    }
}

impl Field for DropGround {
    fn solid(&self, cell: [i32; 3]) -> bool {
        self.read().solid(cell)
    }

    fn wet(&self, cell: [i32; 3]) -> bool {
        self.read().wet(cell)
    }

    fn flow(&self, cell: [i32; 3]) -> [f32; 2] {
        self.read().flow(cell)
    }

    fn deck_solid(&self, space: u32, cell: [i32; 3]) -> Option<bool> {
        self.read().deck_solid(space, cell)
    }

    fn board(&self, pos: [f32; 3], vel: [f32; 3]) -> Option<Boarding> {
        self.read().board(pos, vel)
    }
}

impl Decks {
    /// 掉落域要读的地面，见 [`AuthorityState::ground_drops`]。
    pub(in crate::authority) fn with_ground(mut self, ground: Arc<DropGround>) -> Self {
        self.ground = ground;
        self
    }

    /// 全部大环在 `now_ms` 时的样子。
    fn drop_decks(&self, now_ms: u64) -> Vec<Deck<'_>> {
        let all = self.rings.keys().filter_map(|key| {
            let deck = self.at(key.0, now_ms)?;
            Some(Deck {
                key: key.0,
                space: deck.space,
                placed: deck.placed,
            })
        });
        all.collect()
    }

    /// 大环 `space` 上的一点此刻在主世界哪里。
    pub(in crate::authority) fn drop_place(
        &self,
        (space, at): (u32, [f32; 3]),
        now_ms: u64,
    ) -> Option<[f64; 3]> {
        self.rings.get(&SpaceKey(space))?;
        let deck = self.at(space, now_ms)?;
        Some(deck.placed.point_out(at.map(f64::from)))
    }

    /// 上面躺着东西的环不收走。
    pub(super) fn littered(drops: Option<&DropsSnapshot>, key: SpaceKey) -> bool {
        drops.is_some_and(|s| s.drops.iter().any(|d| d.space == Some(key.0)))
    }
}

impl AuthorityState {
    /// 抄下每个掉落物周围的格子和各座环的姿态，够接下来 `ms` 毫秒用。每次推进掉落物之前调用。
    pub(in crate::authority) fn ground_drops(&mut self, ms: u64) -> Result<()> {
        let drops = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID);
        if drops.is_none_or(|(_, s)| s.drops.is_empty()) {
            return Ok(());
        }
        let registry = self.physics_blocks()?;
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        let (_, drops) = self
            .world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .context("missing drops")?;
        let decks = self.decks.drop_decks(self.world.now_ms());
        let ground = Ground {
            world: &Land(terrain),
            registry: &*registry,
            decks: &decks,
        };
        let piles = drops.drops.iter().map(|d| (d.space, d.pos, d.vel));
        let seconds = ms as f32 / 1000.0;
        self.decks
            .ground
            .lay(Gathered::around(&ground, piles, seconds));
        Ok(())
    }

    /// `player` 要捡的那一堆此刻在主世界哪一格；躺在环上时另给出玩家在环的格子坐标里的脚底位置。
    pub(in crate::authority) fn pile_spot(
        &self,
        player: PlayerId,
        pile: &DropView,
    ) -> Result<([i32; 3], Option<[f32; 3]>)> {
        let Some(space) = pile.space else {
            return Ok((pile.pos.map(|v| v.floor() as i32), None));
        };
        let at = self
            .decks
            .drop_place((space, pile.pos), self.world.now_ms())
            .context("drop ring missing")?;
        let me = self.aboard(player).filter(|a| a.space == space);
        let me = me.context("not on that ring")?.feet;
        // 人和东西可能写成差整圈的坐标，换成最近的写法。
        let foot = me.map(|v| v.floor() as i32);
        let close = near(foot, pile.pos);
        let feet = std::array::from_fn(|i| me[i] + (close[i] - foot[i]) as f32);
        Ok((at.map(|v| v.floor() as i32), Some(feet)))
    }

    /// 丢东西时把人放在哪：主世界的规则从脚底往正上方量眼睛，站在环上或歪着的车上的人眼睛不在那里，
    /// 所以给出让眼睛落在真正位置的脚底。
    pub(in crate::authority) fn throw_stance(&self, player: PlayerId) -> Option<[f32; 3]> {
        let on = self.aboard(player).and_then(|a| {
            let deck = self.decks.at(a.space, self.world.now_ms())?;
            let [x, y, z] = a.feet;
            Some(deck.placed.point_out([x, y + EYE, z].map(f64::from)))
        });
        match on {
            Some([x, y, z]) => Some([x as f32, y as f32 - EYE, z as f32]),
            None => self.player_position(player),
        }
    }
}
