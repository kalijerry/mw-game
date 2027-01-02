//! 从 `physics` 拆出：`step_physics`、`seed`、`set_fall_mode` 等。

use super::*;

impl AuthorityState {
    /// 把物理推进到世界时钟，拟议的格子变化经地形命令提交。
    pub(in crate::authority) fn step_physics(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        let sim = self.sim_range();
        let blocks = self.physics_blocks()?;
        let env_view = self.wildlife.env_view();
        let snowing = env_view.precipitation > 0;
        let thundering = env_view.thunder;
        let outdoors = self.route.cur_dim.is_main();
        let gravity = self.cur_dim_gravity_accel();
        let seed = self.wildlife.env.seed();
        let skip_managed = self.dim.farm.is_some();
        let prev_ms = self.wildlife.physics.state.now_ms();
        let steps = snow_steps(prev_ms, now);
        let craft_cover = self.dim.decks.craft_aabbs();
        let proposed = {
            let (_, terrain) = self
                .dim
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .context("missing terrain snapshot")?;
            self.dim.sim_cache.refresh_terrain(sim.as_ref(), terrain);
            let host = &mut self.dim.wildlife.physics;
            host.state.set_random_seed(seed);
            let view = Cells {
                terrain,
                blocks: &blocks,
            };
            host.observe(&view, &self.dim.chunk_revs);
            let picked = sim.as_ref().map(|_| self.dim.sim_cache.terrain_picked());
            let active_chunks = sim.as_ref().map(|_| self.dim.sim_cache.terrain_active());
            let loaded_chunks: Vec<Pos> = match picked {
                Some(list) => list.iter().copied().map(at).collect(),
                None => terrain.chunks.keys().copied().map(at).collect(),
            };
            let mut proposed = host
                .state
                .advance_with_gravity(&view, now, active_chunks, gravity);
            let grown = host.state.advance_random_ticks(
                &view,
                now,
                active_chunks,
                &loaded_chunks,
                skip_managed,
            );
            proposed.sets.extend(grown);
            if outdoors {
                let kind = |x: Coord, z: Coord| precipitation_at(seed as i64, x, z);
                let fallen: BTreeMap<Pos, BlockId> = steps
                    .flat_map(|step| match picked {
                        Some(list) if snowing => {
                            snowfall(&view, &*blocks, seed, step, list.iter().copied(), kind)
                        }
                        Some(list) => snowmelt(&view, &*blocks, seed, step, list.iter().copied()),
                        None if snowing => snowfall(
                            &view,
                            &*blocks,
                            seed,
                            step,
                            terrain.chunks.keys().copied(),
                            kind,
                        ),
                        None => {
                            snowmelt(&view, &*blocks, seed, step, terrain.chunks.keys().copied())
                        }
                    })
                    .map(|(p, b)| ([p.x, p.y, p.z], b))
                    .collect();
                proposed.sets.extend(fallen);
                let active_list: Vec<ChunkPos> = match picked {
                    Some(list) => list.to_vec(),
                    None => terrain.chunks.keys().copied().collect(),
                };
                let all_list: Vec<ChunkPos> = if thundering {
                    terrain.chunks.keys().copied().collect()
                } else {
                    Vec::new()
                };
                let hazards = hazards::collect_env_hazards(
                    &mut host.state,
                    &view,
                    &blocks,
                    mw_mod_voxel_sim::SimWindow {
                        seed,
                        from_ms: prev_ms,
                        to_ms: now,
                    },
                    &active_list,
                    &all_list,
                    &craft_cover,
                    snowing,
                    thundering,
                    kind,
                );
                proposed.sets.extend(hazards);
            }
            proposed
        };
        let mut proposed = proposed;
        self.clear_partners(&mut proposed.broke, &mut proposed.sets)?;
        if proposed.sets.is_empty() && proposed.loose.is_empty() {
            return Ok(());
        }
        if !proposed.sets.is_empty() {
            let edits = group(&proposed.sets);
            // 与单机一致：地形拒绝写入（区块恰在此刻被淘汰）时丢弃这一批，队列由后续区块事件重建。
            if !self.land_bulk(&edits)? {
                let back: Vec<Pos> = proposed.loose.iter().flatten().map(|&(p, _)| p).collect();
                self.wildlife.defer_loose(&back);
                return Ok(());
            }
            let mut recorded = 0usize;
            for (pos, cells) in edits {
                let key = at(pos);
                let rev = self.chunk_revs.get(&key).copied().unwrap_or(0);
                self.wildlife.physics.revs.insert(key, rev);
                let origin = pos.origin();
                for (p, id) in &cells {
                    if recorded >= crate::authority::service::inspect::MAX_BATCH_RECORD / 2 {
                        break;
                    }
                    let name = self
                        .catalog
                        .block_names
                        .get(id.0 as usize)
                        .map_or("", String::as_str);
                    let cause = if name.contains("water") || name.contains("lava") {
                        mw_optrace::history::ChangeCause::Fluid
                    } else {
                        mw_optrace::history::ChangeCause::Physics
                    };
                    let world_pos = origin.offset([p.x, p.y, p.z].map(i32::from));
                    self.debug.inspect_log.record(
                        now,
                        mw_optrace::history::HistoryTarget::Block([
                            world_pos.x,
                            world_pos.y,
                            world_pos.z,
                        ]),
                        cause,
                        format!("set {name}"),
                    );
                    recorded += 1;
                }
                if let Some(seen) = self.wildlife.physics.seen.get_mut(&pos) {
                    cells.into_iter().for_each(|(p, id)| {
                        seen.set(p, id);
                    });
                }
            }
            self.spawn_leaf_decay_drops(&proposed.decayed, &proposed.broke)?;
        }
        self.launch_loose(proposed.loose)
    }
}

impl super::super::Wildlife {
    /// 世界种子，查地区降水用。
    pub(in crate::authority) fn seed(&self) -> u64 {
        self.env.seed()
    }

    /// 设置重力方块下落模式，见 [`PhysicsState::set_fall_mode`]。
    pub(in crate::authority) fn set_fall_mode(&mut self, mode: FallMode) {
        self.physics.state.set_fall_mode(mode);
    }

    /// 设置体素物理宿主的运行期重力加速度向量（格/秒²）。
    pub(in crate::authority) fn set_gravity(&mut self, gravity: [f64; 3]) {
        self.physics.state.set_gravity(gravity);
    }

    /// 读取体素物理宿主当前的运行期重力加速度向量（格/秒²）。
    #[cfg(test)]
    pub(in crate::authority) fn gravity(&self) -> [f64; 3] {
        self.physics.state.gravity()
    }

    /// 设置随机刻速率（`randomTickSpeed`，物理域夹紧到 `0..=MAX_RANDOM_TICK_SPEED`）。
    pub(in crate::authority) fn set_random_tick_speed(&mut self, speed: u32) {
        self.physics.state.set_random_tick_speed(speed);
    }

    /// 读取当前随机刻速率（夹紧后的物理域值）。
    #[cfg(test)]
    pub(in crate::authority) fn random_tick_speed(&self) -> u32 {
        self.physics.state.random_tick_speed()
    }

    /// 将这些重力方块退回逐格下落兜底。
    pub(in crate::authority) fn fall_in_grid(&mut self, positions: &[Pos]) {
        if !positions.is_empty() {
            self.physics.state.fall_in_grid(positions);
        }
    }

    /// 瞬态失败时将这些重力方块放回待查队列，下步重试刚体移交。
    pub(in crate::authority) fn defer_loose(&mut self, positions: &[Pos]) {
        if !positions.is_empty() {
            self.physics.state.defer_loose(positions);
        }
    }

    /// 读取指定坐标的堆肥桶层数（`0..=8`）。
    pub(in crate::authority) fn composter_level(&self, pos: Pos) -> u8 {
        self.physics.state.composter_level(pos)
    }

    /// 读取指定坐标堆肥桶的比较器模拟信号强度（`0..=8`）。
    pub(in crate::authority) fn composter_signal(&self, pos: Pos) -> u8 {
        self.physics.state.composter_signal(pos)
    }

    /// 暂存一次堆肥桶操作，待原子提交成功后再落实。
    pub(in crate::authority) fn set_pending_compost(
        &mut self,
        op: crate::authority::hand_use::base_farming::plan_use::PendingCompost,
    ) {
        self.physics.pending_compost = Some(op);
    }

    /// 清空上次命令遗留的待决堆肥操作。
    pub(in crate::authority) fn clear_pending_compost(&mut self) {
        self.physics.pending_compost = None;
    }

    /// 将已提交命令对应的堆肥操作落实到物理域状态。
    pub(in crate::authority) fn commit_pending_compost(&mut self) {
        use crate::authority::hand_use::base_farming::plan_use::PendingCompost;
        let Some(op) = self.physics.pending_compost.take() else {
            return;
        };
        let seed = self.env.seed();
        match op {
            PendingCompost::Add { pos, item, salt } => {
                self.physics.compost_nonce = self.physics.compost_nonce.wrapping_add(1);
                let mixed_salt = salt
                    ^ self
                        .physics
                        .compost_nonce
                        .wrapping_mul(0x9E37_79B9_7F4A_7C15);
                self.physics
                    .state
                    .composters_mut()
                    .add_item(pos, &item, seed, mixed_salt);
            }
            PendingCompost::Harvest { pos } => {
                self.physics.state.composters_mut().harvest(pos);
            }
        }
    }
}

impl AuthorityState {
    /// 读取指定坐标堆肥桶向比较器提供的模拟信号强度（`0..=8`）。
    #[allow(dead_code)]
    pub(in crate::authority) fn composter_signal(&self, pos: Pos) -> u8 {
        self.dim.wildlife.composter_signal(pos)
    }

    /// 设置全部已挂载维度的随机刻速率（`randomTickSpeed`，物理域夹紧到 `0..=MAX_RANDOM_TICK_SPEED`）。
    pub(in crate::authority) fn set_random_tick_speed(&mut self, speed: u32) {
        for w in self.wildlifes_mut() {
            w.set_random_tick_speed(speed);
        }
    }
}
