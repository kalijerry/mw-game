//! 从 `headless` 拆出：`receive`、`send`、`tick` 等。

use super::*;

impl Drop for Headless {
    fn drop(&mut self) {
        self.auth.close();
    }
}

impl Headless {
    /// 收下服务端发来的东西，装进游戏和背包。一帧之前调用。
    pub fn receive(&mut self, game: &mut VoxelGame, items: &ItemRegistry, inv: &mut PlayerInv) {
        for event in self.session.poll_events() {
            // 只改世界的事件走桌面端同一份处理。
            let Applied::Left(event) = apply_world(game, &self.session, event, None) else {
                continue;
            };
            match event {
                SessionEvent::ChestContents { pos, data, .. } => {
                    self.chest_wait = self.chest_wait.saturating_sub(1);
                    self.chest = data.map(|data| (pos, data));
                }
                SessionEvent::ChestQueryFailed { .. } => {
                    self.chest_wait = self.chest_wait.saturating_sub(1);
                }
                SessionEvent::MachineContents { pos, data, .. } => {
                    self.machine_failed.remove(&pos);
                    let bytes = data.as_deref().unwrap_or_default();
                    if game.apply_remote_casting(pos, bytes) {
                        self.beds += 1;
                    } else {
                        self.replaced.extend(self.machine.replace((pos, data)));
                    }
                }
                SessionEvent::MachineQueryFailed { pos, .. } => {
                    game.remote_quick_failed(BlockPos::new(pos[0], pos[1], pos[2]));
                    if self.machine_failed.len() >= MAX_MACHINE_FAILED
                        && !self.machine_failed.contains(&pos)
                    {
                        self.machine_failed.pop_first();
                    }
                    self.machine_failed.insert(pos);
                }
                SessionEvent::VaultContents { view, .. } => self.vault = Some(Ok(view)),
                SessionEvent::VaultQueryFailed { error, .. } => self.vault = Some(Err(error)),
                SessionEvent::ChatMessage { text, .. } => self.told.push(text),
                SessionEvent::Inventory { data, .. } => self.inventory = Some(data),
                SessionEvent::Waypoints(book) => self.waypoints = Some(book),
                // 和桌面端一样收尾预测：确认后等下一份区块，没执行就撤掉。
                SessionEvent::CommandAck { prediction, .. } => {
                    if self.pending.remove(&prediction) == Some(Tell::Respawn) {
                        game.remote_respawned();
                    }
                    game.await_remote_snapshot(prediction.0);
                    self.outcomes.insert(prediction, Ok(()));
                }
                SessionEvent::CommandErr {
                    prediction,
                    failure,
                    error,
                    ..
                } => {
                    if let Some(tell) = self.pending.remove(&prediction) {
                        game.remote_refused(tell);
                    }
                    match failure {
                        CommandFailure::Unknown => game.await_remote_snapshot(prediction.0),
                        _ => game.reject_remote_edit(prediction.0),
                    }
                    self.outcomes.insert(prediction, Err(error));
                }
                SessionEvent::Died { relic, cause, .. } => {
                    let death = game.remote_death(relic, cause);
                    self.died = Some((death.source, death.relic));
                }
                SessionEvent::StateChanged(SessionState::Disconnected { reason }) => {
                    self.lost = Some(reason);
                }
                SessionEvent::ServerCommandResult { ok, message, .. } => {
                    self.replies.push((ok, message));
                }
                _ => {}
            }
        }
        if self.pending.is_empty() {
            if let Some(data) = self.inventory.take() {
                match mw_play::decode_server_inventory(items, &data) {
                    Ok(next) => {
                        *inv = next;
                        game.adopt_server_selection(inv.selected);
                        self.inventories += 1;
                    }
                    Err(e) => self.lost = Some(e),
                }
            }
        }
    }

    /// 一帧之后：上报位姿，把这一帧的改动和操作发出去。
    pub fn send(&mut self, game: &mut VoxelGame, dt: f32) {
        if !game.remote_ready() {
            return;
        }
        let player = game.player();
        self.session.set_pose(Some(PlayerPose {
            feet: player.body.pos.to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            crouching: player.body.crouching,
            aboard: game.deck_pose().map(|d| Aboard {
                space: d.space,
                feet: d.feet,
                yaw: d.yaw.rem_euclid(std::f32::consts::TAU),
                pitch: d.pitch,
            }),
            // 和桌面端一样报升降台的跨层方向，服务端据此认可跨层位移。
            lift: game.lift_report().map(|up| match up {
                true => LiftDir::Up,
                false => LiftDir::Down,
            }),
            ..Default::default()
        }));
        self.session.set_loaded_chunks(game.loaded_chunks());
        // 和桌面端一样每帧交出手里已有的载具和按键，服务端才会回载具画面。
        self.session.ask_vehicles(game.vehicle_ask());
        self.session.steer(game.helm_ask());
        // 机器在不在转由服务端说了算，到时间问一次。
        if let Some(cells) = game.motion_ask(mw_net::MAX_MOTIONS) {
            self.session.ask_motions(cells);
        }
        // 同一帧里换格又挖放时，选格要排在前面，不然服务端还按上一格的东西算。
        if let Some(cmd) = game.remote_select_cmd() {
            self.command_seen(cmd, None);
        }
        let (session, pending) = (&self.session, &mut self.pending);
        game.send_remote_edits(|pos, block, click| {
            let pos = [pos.x, pos.y, pos.z];
            let key = session.send(edit_cmd(pos, block, click))?;
            pending.insert(key, Tell::Quiet);
            Some(key.0)
        });
        for pos in game.take_remote_queries() {
            self.machine_failed.remove(&pos);
            self.session.query_machine(pos);
        }
        let mut cmds: Vec<RemoteCmd> = game.remote_use_cmds();
        cmds.extend(game.remote_attack_cmd());
        cmds.extend(game.remote_pickups((dt * 1000.) as u32));
        for cmd in cmds {
            let target = game.seen_target(&cmd);
            self.command_seen(cmd, target);
        }
        crate::note_edits(game, &self.session);
    }

    /// 服务端世界走一拍。
    pub fn tick(&self) -> Result<(), String> {
        self.auth.tick().map_err(|e| format!("{e:#}"))
    }

    /// 写盘，返回时已经落盘。
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        self.auth
            .save_at_boundary(dir)
            .map_err(|e| format!("{e:#}"))
    }
}
