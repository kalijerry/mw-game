//! 从 `streamer` 拆出：`update`、`collect`。

use super::*;

impl ChunkStreamer {
    /// 推进一步。`eye` 是玩家的世界坐标。每帧调用一次，耗时由 [`StreamConfig`] 限定。
    pub fn update(&mut self, eye: BlockPos) -> StreamUpdate {
        let from = std::mem::replace(&mut self.center, eye.chunk());
        let mut out = StreamUpdate::default();
        out.removed.append(&mut self.revoked);
        let t = Instant::now();
        if self.depth.tick(t, &self.worker_ns) {
            self.pace_jump(from, t);
        }
        let moved = self.center != self.planned_at;
        // 改视距、观察点或保留集合会令 planned_at 失效，即便这一帧恰好跨了一列。
        let step = moved
            && self.planned_at == from
            && self.center.y == from.y
            && self.center.dist_sq(from) == 1;
        if moved {
            self.planned_at = self.center;
            self.load_cursor = 0;
            self.resume_visible_meshes();
            self.recheck_light_range();
        }
        let edge = self.unload_edge(step, from);
        let planning = self.plan_gate.begin(moved, &self.world);
        if planning {
            self.retry_watched();
            if self.load_cursor >= self.load_offsets.len() {
                self.load_cursor = 0;
            }
        }
        // 原地重试缺块时继续原有的卸载计划。切勿每八帧再排序数万块和释放临时边界。
        let replan = planning && (moved || self.pending_unload.is_empty());
        let unload = if replan {
            let unload = self.planned_unload(edge);
            self.start_unload(unload, step)
        } else {
            self.resume_unload()
        };
        self.unload_slice(&unload, &mut out);
        self.timings.plan += t.elapsed();
        // 先核对分环，避免同一帧收回按旧设置建出的网格。
        let t = Instant::now();
        self.retier();
        self.timings.meshes += t.elapsed();
        // 先卸载再收结果：刚卸载的区块若有网格在这一帧做完，就不会撤下又重新上屏。
        let t = Instant::now();
        self.collect();
        self.timings.collect += t.elapsed();
        self.metrics.record_peaks(self.stats());
        let t = Instant::now();
        // 只认同一次规划里从头走完的整圈。分帧推进时，前面经过的区块可能已被撤销。
        let full_scan =
            replan && self.pending_unload.is_empty() && self.load_cursor == 0 && !self.has_watch();
        self.request_generation_cursor();
        // 请求失败也要等收结果才离开 generating，所以下轮仍会按原节奏查缺补漏。
        if full_scan && self.load_cursor == self.load_offsets.len() && self.generating.is_empty() {
            self.plan_gate.complete = Some(self.world.loaded_stamp());
        }
        self.metrics.record_peaks(self.stats());
        self.timings.plan += t.elapsed();
        let t = Instant::now();
        self.insert_arrived();
        self.timings.insert += t.elapsed();
        let t = Instant::now();
        self.request_light();
        self.timings.light += t.elapsed();
        let t = Instant::now();
        let group_committed = self.step_group(&mut out);
        if group_committed {
            mw_trace::zone!("stream.upload.atomic", out.meshes.len());
        }
        self.request_meshes(&mut out);
        self.send_uploads(&mut out, group_committed);
        self.timings.meshes += t.elapsed();
        self.metrics.record_peaks(self.stats());
        out
    }

    pub(super) fn collect(&mut self) {
        let budget = budget::Budget::new(self.depth.time_per_frame(budget::COLLECT));
        let mut handled = 0;
        loop {
            if handled > 0 && budget.spent() {
                break;
            }
            let Ok(msg) = self.rx.try_recv() else {
                break;
            };
            handled += 1;
            match msg {
                Msg::Generated(pos, Some(chunk)) => {
                    self.diag.mark(pos, StreamChunkStage::Received);
                    self.arrived.push_back((pos, chunk));
                }
                Msg::Generated(pos, None) => {
                    self.generating.remove(&pos);
                }
                Msg::Lit {
                    pos,
                    serial,
                    region,
                } => {
                    let current =
                        self.waiting_light.has_parked() && self.lighting.get(&pos) == Some(&serial);
                    self.apply_light(pos, serial, region);
                    // 修订号过期时写回会重新标脏。迟到的旧任务不能替新一代报就绪。
                    if current && self.world.light_settled(pos) && !self.world.light_dirty(pos) {
                        self.waiting_light.lit(pos);
                    }
                }
                Msg::Meshed {
                    pos,
                    serial,
                    interactive,
                    source,
                    opaque,
                    translucent,
                    lamps,
                } => {
                    self.meshing -= 1;
                    let current =
                        self.latest.get(&pos) == Some(&serial) && self.world.is_loaded(pos);
                    let grouped = self.groups.answers(pos, serial);
                    if !current {
                        continue;
                    }
                    let key = [pos.x, pos.y, pos.z];
                    let mesh =
                        (!opaque.is_empty() || !translucent.is_empty()).then_some(ChunkMesh {
                            key,
                            revision: serial,
                            opaque,
                            translucent,
                            lamps,
                        });
                    if grouped {
                        self.groups.keep(pos, serial, mesh);
                        self.diag.mark(pos, StreamChunkStage::WaitUpload);
                    } else if !self.groups.holds(&pos) {
                        self.queue_upload(pos, serial, interactive, source, mesh);
                    }
                }
            }
        }
    }
}
