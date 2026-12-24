//! 从 `online` 拆出：`deck_pose`、`deck_point`、`correct_position` 等。

use super::*;

/// 脚下几格之内有方块可踩，跳起来和站在方块边上的都算。
pub(super) fn stands(space: &Space, registry: &Registry, feet: Vec3) -> bool {
    let at = cell_at(feet.as_dvec3());
    (-1..=1).any(|x| {
        (-1..=1).any(|z| {
            (-BELOW..=0).any(|y| {
                let p = BlockPos::new(at.x + x, at.y + coord(y), at.z + z);
                registry.is_solid(space.get(p))
            })
        })
    })
}

impl VoxelGame {
    /// 站在哪辆载具或哪座大环的哪里，坐着也算。在车上跳得太高、脚下没有甲板时不算，与服务端同一条规矩。
    pub fn deck_pose(&self) -> Option<DeckPose> {
        let host = &self.dim.spaces;
        let yard = host.yard.as_ref()?;
        if let Some(key) = yard.driving {
            let core = yard.fleet.core(key)?;
            let north = super::super::aboard::north(&yard.fleet.shown(key)?);
            return Some(DeckPose {
                space: key.0,
                feet: [
                    core.x as f32 + 0.5,
                    core.y as f32 + 1.0,
                    core.z as f32 + 0.5,
                ],
                yaw: self.player.look.yaw - north,
                pitch: self.player.look.pitch,
            });
        }
        let key = host.rider.current()?;
        let inner = host.stash?.inner;
        let ring = host.rings.contains_key(&key);
        (ring || stands(host.spaces.get(key)?, &self.registry, inner.pos.as_vec3())).then(|| {
            DeckPose {
                space: key.0,
                feet: inner.pos.as_vec3().to_array(),
                yaw: inner.look.yaw,
                pitch: inner.look.pitch,
            }
        })
    }

    /// 载具或大环上的一点此刻画在世界哪里。看不到那辆、那座时为 `None`。
    pub fn deck_point(&self, space: u32, feet: [f32; 3]) -> Option<DVec3> {
        let (key, feet) = (SpaceKey(space), feet.map(f64::from));
        let at = match self.dim.spaces.placed(key) {
            Some(ring) => ring.point_out(feet),
            None => {
                let yard = self.dim.spaces.yard.as_ref()?;
                yard.fleet.shown(key)?.point_out(feet)
            }
        };
        Some(DVec3::from(at))
    }

    /// 服务端没采纳本机报的位置，退回它认的地方。`deck` 是它认为玩家站着的载具或大环，和格子坐标。
    pub fn correct_position(&mut self, feet: [f64; 3], deck: Option<(u32, [f32; 3])>) {
        // 坐着的人跟着座位，不用退。
        if self.driving().is_some() {
            return;
        }
        let host = &mut self.dim.spaces;
        let on = host.rider.current().map(|k| k.0);
        if let (Some((space, at)), Some(stash)) = (deck, host.stash.as_mut()) {
            if on == Some(space) {
                let at = Vec3::from_array(at).as_dvec3();
                (stash.inner.pos, stash.inner.previous) = (at, at);
                stash.inner.vel = Vec3::ZERO;
                return;
            }
        }
        if let Some((space, at)) = deck {
            let look = self.player.look;
            if self
                .dim
                .spaces
                .put_on_ring(SpaceKey(space), Vec3::from_array(at), look)
            {
                return;
            }
        }
        let shown = deck.and_then(|(space, at)| self.deck_point(space, at));
        self.dim.spaces.rider = Rider::default();
        self.dim.spaces.stash = None;
        self.player
            .teleport(shown.unwrap_or(DVec3::from_array(feet)));
    }
}

impl SpaceHost {
    /// 借出本机先画的挖放。
    pub(in crate::spaces) fn with_guesses(&mut self, act: impl FnOnce(&mut Playback, &mut Spaces)) {
        if let Some(yard) = self.yard.as_mut() {
            act(&mut yard.online.playback, &mut self.spaces);
        }
    }
}
