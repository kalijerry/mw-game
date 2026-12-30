//! 从 `players` 拆出：`visible`、`between`、`at` 等。

use super::*;

pub(super) fn in_water(game: &VoxelGame, at: DVec3) -> bool {
    let c = mw_player::cell_at(at);
    let block = game.block(BlockPos::new(c.x, c.y, c.z));
    block
        .and_then(|id| game.registry().def(id))
        .is_some_and(|d| d.name.starts_with("base:water"))
}

impl VoxelView for Occlusion<'_> {
    fn medium(&self, cell: CellVec) -> Medium {
        if self
            .0
            .block(BlockPos::new(cell.x, cell.y, cell.z))
            .is_some_and(|id| !self.0.registry().is_opaque(id))
        {
            Medium::Air
        } else {
            Medium::Solid
        }
    }
}

impl Peers {
    /// 只读查询远端玩家当前插值后的胸口世界坐标；超时或不在可见表时返回 `None`。
    pub(in super::super) fn chest_of(&self, game: &VoxelGame, id: u64) -> Option<[f64; 3]> {
        let t = self.visible.get(&id)?;
        if t.received.elapsed() >= LEASE {
            return None;
        }
        let alpha = (t.received.elapsed().as_secs_f32() / 0.08).min(1.);
        let step = Step::between(game, &t.previous, &t.current);
        let (feet, ground) = step.at(game, alpha);
        Some((feet + (ground * Vec3::Y * 1.2).as_dvec3()).to_array())
    }

    /// 看得见的其他玩家：身体怎么画，和头顶姓名挂在哪。
    pub(in super::super) fn visible(
        &mut self,
        game: &VoxelGame,
        eye: DVec3,
    ) -> (Vec<Person>, Vec<Avatar<'_>>) {
        self.visible
            .iter_mut()
            .filter_map(|(&id, t)| {
                if t.received.elapsed() >= LEASE {
                    return None;
                }
                let alpha = (t.received.elapsed().as_secs_f32() / 0.08).min(1.);
                let step = Step::between(game, &t.previous, &t.current);
                let (feet, ground) = step.at(game, alpha);
                let yaw = step.yaw[1] - step.yaw[0];
                let yaw = step.yaw[0] + yaw.sin().atan2(yaw.cos()) * alpha;
                let now = Instant::now();
                let dt = now.duration_since(std::mem::replace(&mut t.drawn, now));
                let (turn, yaw) = t.footing.follow(ground, yaw, dt.as_secs_f32());
                let head = feet + (turn * Vec3::Y * 1.6).as_dvec3();
                let delta = (head - eye).as_vec3();
                let distance = delta.length();
                let cell = mw_player::cell_at(feet);
                if distance < 0.5
                    || distance > game.view_distance() as f32 * 16.
                    || (step.deck.is_none()
                        && game.block(BlockPos::new(cell.x, cell.y, cell.z)).is_none())
                {
                    return None;
                }
                let show = distance <= 40.
                    && mw_player::raycast(&Occlusion(game), eye, delta, distance).is_none();
                // 协议只带位置和朝向：游泳按身处的方块推断，跳和落由竖直移动推断。
                let wet = step.deck.is_none() && in_water(game, feet + DVec3::Y * 0.6);
                let chest_key = self.armor.get(&id).and_then(|slots| slots[1].as_deref());
                let wing_tile = chest_key
                    .filter(|k| k.strip_prefix("base:").unwrap_or(k) == "aero_glider")
                    .and_then(|k| game.armor_tile_of(k));
                let person = Person {
                    turn,
                    pace: Some(t.pace),
                    held: self.held.get(&id).map(|key| game.held_shape_of(key)),
                    off: self.off.get(&id).map(|key| game.held_shape_of(key)),
                    armor: self.armor.get(&id).map_or([None; 4], |slots| {
                        std::array::from_fn(|i| {
                            slots[i].as_deref().and_then(|key| game.armor_tile_of(key))
                        })
                    }),
                    wing_tile,
                    gliding: wing_tile.is_some() && t.current.prone && !t.current.crouching && !wet,
                    pitch: step.pitch[0] + (step.pitch[1] - step.pitch[0]) * alpha,
                    swimming: wet,
                    seated: game.seated_at(step.deck, feet),
                    acting: t.current.swinging,
                    prone: t.current.prone,
                    climbing: step.deck.is_none() && game.climbing_at(feet),
                    eating: t.current.hand == mw_net::HandUse::Eating,
                    draw: match t.current.hand {
                        mw_net::HandUse::Drawing(n) => f32::from(n) / 255.,
                        _ => 0.,
                    },
                    ..Person::standing(id, feet, yaw)
                };
                let label = show.then_some(t.name.as_str());
                Some((person, Avatar { feet, turn, label }))
            })
            .unzip()
    }
}

impl Step {
    pub(super) fn between(game: &VoxelGame, a: &PlayerPose, b: &PlayerPose) -> Self {
        let world = Self {
            deck: None,
            from: a.feet.into(),
            to: b.feet.into(),
            yaw: [a.yaw, b.yaw],
            pitch: [a.pitch, b.pitch],
        };
        let shown = |b: &Aboard| game.deck_point(b.space, b.feet).is_some();
        let Some(on) = b.aboard.filter(shown) else {
            return world;
        };
        let was = a.aboard.filter(|a| a.space == on.space).unwrap_or(on);
        let (from, to) = (Vec3::from(was.feet), Vec3::from(on.feet));
        let step = Self {
            deck: Some(on.space),
            from: from.into(),
            to: to.into(),
            ..world
        };
        // 环上和车上的人都随脚下的地面歪，朝向用格子里的。
        match game.deck_tilt(on.space, on.feet) {
            Some(_) => Self {
                to: game.deck_near(on.space, from, to).into(),
                yaw: [was.yaw, on.yaw],
                pitch: [was.pitch, on.pitch],
                ..step
            },
            None => step,
        }
    }

    /// 走到 `alpha` 时在主世界的位置，以及脚下的歪斜。
    pub(super) fn at(&self, game: &VoxelGame, alpha: f32) -> (DVec3, Quat) {
        let at = self.from.lerp(self.to, f64::from(alpha));
        let on = |key| {
            // 结构里的格子坐标不大，单精度够用。
            let cell = at.as_vec3().to_array();
            Some((game.deck_point(key, cell)?, game.deck_tilt(key, cell)))
        };
        let (feet, turn) = self.deck.and_then(on).unwrap_or((at, None));
        (feet, turn.unwrap_or(Quat::IDENTITY))
    }
}

#[cfg(test)]
mod chest_tests {
    use super::*;

    #[test]
    fn chest_of_returns_remote_chest_and_none_when_missing_or_expired() {
        let game = VoxelGame::open_remote(
            &crate::voxel_pack::models().0,
            mw_net::RemoteChunkSource::pair().0,
            Vec3::ZERO,
            mw_stream::StreamConfig::default(),
            mw_play::PackConfig::sandbox_only(),
        )
        .unwrap();
        let mut peers = Peers::default();
        assert_eq!(peers.chest_of(&game, 7), None);
        let pose = PlayerPose {
            feet: [3.0, 10.0, -4.0],
            ..Default::default()
        };
        peers.replace(
            &game,
            vec![VisiblePlayer {
                id: 7,
                name: "甲".into(),
                pose,
            }],
            Instant::now(),
        );
        let chest = peers.chest_of(&game, 7).expect("visible peer chest");
        assert!((chest[0] - 3.0).abs() < 1e-6);
        assert!((chest[1] - 11.2).abs() < 1e-6);
        assert!((chest[2] + 4.0).abs() < 1e-6);
        peers.visible.get_mut(&7).unwrap().received = Instant::now() - LEASE;
        assert_eq!(peers.chest_of(&game, 7), None);
    }
}
