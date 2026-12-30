//! 从 `sfx` 拆出：`update`。

use super::*;

impl Sfx {
    /// 每帧一次：推进限频重连，比较这一帧和上一帧，该响的响。
    pub fn update(&mut self, game: &VoxelGame, out: &FrameOutput, dt: f32) {
        self.poll_reconnect();
        let dt_ms = (dt * 1000.0) as u32;
        self.mixer.tick(dt_ms);
        self.preview_cooldown_ms = self.preview_cooldown_ms.saturating_sub(dt_ms);
        self.music.set_menu_mode(false);
        let body = &game.player().body;
        let at = body.pos;
        let eye = (at + DVec3::Y).to_array();
        self.mixer.set_listener(Some(eye));
        self.mixer.set_look(out.camera.yaw, out.camera.pitch);
        let probe = |p| {
            let b = game.block(p).filter(|&b| b != mw_world::AIR)?;
            Some(
                game.registry()
                    .def(b)
                    .map_or(Surface::Stone, |d| surface_of(&d.name)),
            )
        };
        let around: Surroundings = surroundings::around(eye, probe);
        let enclosure = surroundings::enclosure(eye, probe);
        self.mixer.set_surroundings(around);
        self.mixer.set_enclosure(enclosure);
        let biome = game.biome_name_at(mw_player::cell_at(at));
        let dim = game.active_dimension_slug();
        let boss_active = game.mainline_hud().boss_active;
        let mood = mw_audio::MusicMood::resolve(
            false,
            around.underwater,
            out.environment.is_night,
            &dim,
            biome,
            boss_active,
        );
        self.music
            .update(dt_ms, mood, &mut self.mixer, &mut self.backend);
        let block_cell = |p| {
            let b = game.block(p)?;
            if b == mw_world::AIR {
                return Some(None);
            }
            Some(game.registry().def(b).map(|d| d.name.as_str()))
        };
        self.ambient.update(
            dt_ms,
            eye,
            biome,
            around,
            enclosure,
            block_cell,
            &mut self.mixer,
            &mut self.backend,
        );
        // 雨雷是环境声，不分方位，不随位置衰减。
        let here = crate::voxel_view::precipitation_near(game, at);
        let raining = here == mw_world::Precipitation::Rain && out.environment.precipitation > 0;
        for cue in self.weather.update_at(&out.environment, here, dt) {
            self.emit(cue);
        }
        let near = || game.sounding_horn_near(eye, horn::RADIUS);
        if let Some(cue) = self.horn.update(dt, eye, near) {
            self.emit(cue);
        }
        let jukeboxes = game.active_jukeboxes();
        self.jukebox.update(
            eye,
            game.music_now_ms(),
            &self.mixer,
            &mut self.backend,
            &jukeboxes,
        );
        let booms: Vec<_> = out
            .fx_events
            .iter()
            .filter_map(|e| match e {
                mw_play::FxEvent::Boom { boom } => Some(**boom),
                _ => None,
            })
            .collect();
        for cue in self.blast.update(dt, eye, self.blast.seen, &booms) {
            self.emit(cue);
        }
        let near = || game.turbine_near(eye, turbine::RADIUS);
        if let Some(cue) = self.turbine.update(dt, eye, near) {
            self.emit(cue);
        }
        let near = || game.machine_voices(eye, machines::RADIUS);
        for cue in self.machines.update(dt, eye, near) {
            self.emit(cue);
        }
        let working = self.turbine.active() || self.machines.active();
        let expected = raining || self.horn.active() || working;
        self.backend.advance_expected(dt_ms, &self.mixer, expected);
        let (rung, bell) = game.bell_rung();
        if rung != self.rung {
            self.rung = rung;
            if rung > 0 {
                self.emit(Cue::new(Sound::Bell).at(bell));
            }
        }
        let moved_3d = self.last_pos.map_or(0.0, |p| (at - p).length());
        let moved = self
            .last_pos
            .map_or(0.0, |p| (at.x - p.x).hypot(at.z - p.z) as f32);
        self.last_pos = Some(at);
        if moved > 4.0 {
            self.flush_subtitles(dt_ms);
            return; // 传送，不算脚步
        }
        let under = BlockPos::new(
            at.x.floor() as Coord,
            (at.y - 0.1).floor() as Coord,
            at.z.floor() as Coord,
        );
        let under_name = game
            .block(under)
            .and_then(|b| game.registry().def(b))
            .map(|d| d.name.as_str());
        let ground = under_name.map_or(Surface::Stone, surface_of);
        if !body.flying {
            if let Some(cue) = self.stepper.update(
                moved,
                body.on_ground && !body.in_liquid,
                body.sprinting,
                body.crouching,
                ground,
            ) {
                materials::emit_step(
                    under_name,
                    ground,
                    at.to_array(),
                    cue.volume,
                    cue.pitch,
                    &mut self.mixer,
                    &mut self.backend,
                );
            }
        }
        if !body.on_ground {
            self.fall_speed = self.fall_speed.max(-body.vel.y);
        } else if !self.was_ground && !body.in_liquid && self.fall_speed > 6.0 {
            let v = (self.fall_speed / 18.0).clamp(0.3, 1.0);
            self.emit(Cue::new(Sound::Land).volume(v).at(eye));
        }
        if body.on_ground {
            self.fall_speed = 0.0;
        }
        self.was_ground = body.on_ground;
        if !body.in_liquid && self.was_liquid {
            self.emit(Cue::new(Sound::SplashOut).at(eye));
            self.swim_dist = 0.0;
        }
        if body.in_liquid && !body.flying {
            self.swim_dist += moved_3d as f32;
            let stride = if body.sprinting { 1.4 } else { 2.0 };
            if self.swim_dist >= stride {
                self.swim_dist -= stride;
                let vol = if body.sprinting { 0.85 } else { 0.65 };
                self.emit(Cue::new(Sound::Swim).volume(vol).at(eye));
            }
        }
        self.was_liquid = body.in_liquid;
        self.mining
            .update(&out.fx_events, dt, &mut self.mixer, &mut self.backend);
        self.naval
            .update(&out.fx_events, &mut self.mixer, &mut self.backend);
        self.notes
            .update(&out.fx_events, &mut self.mixer, &mut self.backend);
        for ev in &out.fx_events {
            match ev {
                mw_play::FxEvent::WaterEnter { at, .. } => {
                    self.swim_dist = 0.0;
                    self.emit(Cue::new(Sound::Splash).at(*at));
                }
                mw_play::FxEvent::FishingSplash { at, .. } => {
                    self.emit(Cue::new(Sound::Splash).volume(0.55).pitch(1.15).at(*at));
                }
                mw_play::FxEvent::FishingBite { at } => {
                    self.emit(Cue::new(Sound::Splash).volume(0.7).pitch(1.38).at(*at));
                }
                mw_play::FxEvent::EatFinish { .. } => self.emit(Cue::new(Sound::Eat)),
                mw_play::FxEvent::Hurt { .. } => {
                    let s = if out.vitals.air_ms == 0 && body.head_in_liquid && !body.head_in_lava {
                        Sound::Drown
                    } else {
                        Sound::Hurt
                    };
                    self.emit(Cue::new(s));
                }
                mw_play::FxEvent::Death { .. } => self.emit(Cue::new(Sound::Death)),
                _ => {}
            }
        }
        self.flush_subtitles(dt_ms);
    }
}
