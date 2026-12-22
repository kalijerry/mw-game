//! 躺在大环上的掉落物：给推进用的地面、在主世界里的位置和朝向、环上的光，以及环没了以后落回主世界。
use super::SpaceHost;
use crate::game::VoxelGame;
use glam::{Quat, Vec3};
use mw_mod_drops::{ItemDrop, DROPS_ID};
use mw_space_drops::Deck;
use mw_space_store::SpaceKey;
use mw_world::Light;
use std::collections::BTreeSet;

impl SpaceHost {
    /// 掉落物能待的大环，按这一帧的姿态。
    pub(crate) fn drop_decks(&self) -> Vec<Deck<'_>> {
        let all = self.rings.keys().filter_map(|&key| {
            Some(Deck {
                key: key.0,
                space: self.spaces.get(key)?,
                placed: self.placed(key)?,
            })
        });
        all.collect()
    }

    /// 环上一点有多亮，与画出来的环面同一份光照。环的网格还没建好时为 `None`。
    fn deck_light(&self, key: SpaceKey, at: [f32; 3]) -> Option<Light> {
        let [x, y, z] = at.map(|v| v.floor() as i32);
        let cell = mw_world::BlockPos::new(x, y, z);
        self.looks.light(key, self.spaces.get(key)?.normalize(cell))
    }
}

impl VoxelGame {
    /// 离玩家腰间 `reach` 米以内的联机掉落堆。躺在脚下这座环上的按环的格子坐标量，别的环上的够不着。
    pub(crate) fn remote_near(&self, reach: f32) -> Vec<u64> {
        let waist = Vec3::Y * 0.9;
        let center = self.player.body.pos + waist;
        let aboard = self.on_space();
        let piles = self.remote_life.iter().flat_map(|l| &l.drops);
        let near = piles.filter_map(|(id, (_, _, drop))| {
            let at = Vec3::from_array(drop.pos);
            let far = match drop.space {
                None => at.distance(center),
                Some(space) => {
                    let (key, feet) = aboard.filter(|(key, _)| key.0 == space)?;
                    self.deck_near(key.0, feet, at).distance(feet + waist)
                }
            };
            (far <= reach).then_some(*id)
        });
        near.collect()
    }

    /// 一堆掉落物在主世界里的位置，以及它脚下的地朝哪边。所在的环还没收到时为 `None`。
    pub fn drop_spot(&self, drop: &ItemDrop) -> Option<(Vec3, Quat)> {
        match drop.space {
            None => Some((Vec3::from(drop.pos), Quat::IDENTITY)),
            Some(space) => Some((
                self.deck_point(space, drop.pos)?,
                self.deck_tilt(space, drop.pos)?,
            )),
        }
    }

    /// 环上的一堆有多亮；在主世界里或者还不知道时为 `None`。
    pub(crate) fn drop_deck_light(&self, drop: &ItemDrop) -> Option<Light> {
        let [x, y, z] = drop.pos;
        let key = SpaceKey(drop.space?);
        self.dim.spaces.deck_light(key, [x, y + 0.2, z])
    }

    /// 上面躺着东西的环。
    pub(super) fn littered(&self) -> BTreeSet<SpaceKey> {
        let drops = self.dim.simulation.state().base.loose.all().iter();
        drops.filter_map(|d| d.space.map(SpaceKey)).collect()
    }

    /// 环要拆了：躺在 `keys` 上的东西换回主世界此刻的位置，接着往下掉。
    pub(super) fn shed_drops(&mut self, keys: &[SpaceKey]) {
        let on = self.littered();
        if !keys.iter().any(|k| on.contains(k)) {
            return;
        }
        let host = &self.dim.spaces;
        let placed: Vec<_> = keys
            .iter()
            .filter_map(|&k| Some((k.0, host.placed(k)?)))
            .collect();
        let Some(state) = self.dim.simulation.edit(DROPS_ID) else {
            return;
        };
        state.base.loose.drops_mut().disembark(&|space, pos| {
            let (_, ring) = placed.iter().find(|(k, _)| *k == space)?;
            Some(ring.point_out(pos.map(f64::from)).map(|v| v as f32))
        });
    }
}
