//! 同步借用应用数组，一次交付帧和所有待上传的增量。常规提交只轮询历史回执。
use super::{
    abi::{Input, Patch},
    HostDrawTimes, Native, WindowDraw,
};
use mw_scene::{delivery::Moment, scene::Frame};
use std::time::{Duration, Instant};

fn elapsed(start: Instant) -> f32 {
    start.elapsed().as_secs_f32() * 1000.
}

impl Native {
    pub(super) fn poll(&mut self) -> Result<(), String> {
        self.reply = self.device.poll_completed()?;
        self.shots.collect(&mut self.device, &self.reply)
    }
    fn accepted(&mut self) {
        self.world.geometry.clear_pending();
        self.canvas.clear_pending();
        self.pending_tiles = Vec::new();
    }
    pub(super) fn background(&mut self) -> Result<(), String> {
        self.poll()?;
        if self.world.has_pending_uploads() && !self.drained_this_frame {
            let start = Instant::now();
            crate::probe::timed("upload.chunks", || {
                self.world.drain_uploads(self.last_eye, false)
            });
            self.metrics.pack += elapsed(start);
        }
        self.drained_this_frame = false;
        let mut patches = Vec::new();
        self.world.geometry.patches(&mut patches);
        self.canvas.patches(&mut patches);
        if !self.pending_tiles.is_empty() {
            patches.push(Patch::new(2, 0, &self.pending_tiles));
        }
        if !patches.is_empty() {
            self.reply = self.device.upload(self.world.stamp, &patches)?;
            self.sample([0., 0.])?;
            self.accepted();
        }
        Ok(())
    }
    pub(super) fn paint(
        &mut self,
        frame: &Frame<'_>,
        moment: Option<&Moment>,
        window: WindowDraw<'_>,
    ) -> Result<(), String> {
        if let Some(error) = self.problem.take() {
            return Err(error);
        }
        self.poll()?;
        let WindowDraw {
            ctx,
            full,
            shot,
            targets,
        } = window;
        let hud = Instant::now();
        let output = self.output();
        self.canvas.build(ctx, full, self.layout, self.size, output);
        let hud = elapsed(hud);
        if self.size.contains(&0) {
            return self.background();
        }
        let scene = Instant::now();
        if moment.is_none() {
            self.canvas.hand.clear();
        }
        self.last_eye = frame.eye;
        let force_drain = shot.is_some() || targets.is_some();
        if self.world.has_pending_uploads() && (force_drain || !self.drained_this_frame) {
            let start = Instant::now();
            crate::probe::timed("upload.chunks", || {
                self.world.drain_uploads(frame.eye, force_drain)
            });
            self.metrics.pack += elapsed(start);
        }
        self.drained_this_frame = false;
        let counts = self.draws.prepare(&mut self.world, frame, moment.is_some());
        let view = self.view(frame, moment, counts);
        let capture = shot.map_or(0, |p| {
            self.shots
                .request(p, [output[0] / self.eyes * self.eyes, output[1]])
        });
        let mut changes = Vec::new();
        self.world.geometry.patches(&mut changes);
        self.canvas.patches(&mut changes);
        if !self.pending_tiles.is_empty() {
            changes.push(Patch::new(2, 0, &self.pending_tiles));
        }
        let stamp = self.world.stamp;
        let data = Input {
            stamp,
            changes: &changes,
            frame: moment.map_or(0, |m| m.frame),
            sim_ms: moment.map_or(0, |m| m.sim_ms),
            capture,
            view,
            objects: &self.draws.rows,
            hand: &self.canvas.hand,
            ui: &self.canvas.ui,
            lamps: &self.draws.lamps,
        };
        let scene = elapsed(scene);
        let before = self.reply.submitted;
        self.reply = crate::probe::timed("native.submit", || self.device.submit_frame(data))?;
        self.delivered = self.reply.rendered != 0
            && self.reply.submitted > before
            && self.reply.world == stamp.world
            && self.reply.sequence == stamp.sequence
            && moment.is_some_and(|m| self.reply.frame == m.frame)
            && !self.world.has_pending_uploads();
        self.times = HostDrawTimes {
            scene,
            hud,
            slot_wait: self.reply.wait_ms,
            acquire: self.reply.acquire_ms,
            present: self.reply.present_ms,
            submit: (self.reply.submit_ms
                - self.reply.wait_ms
                - self.reply.acquire_ms
                - self.reply.present_ms)
                .max(0.),
            ..Default::default()
        };
        if capture != 0 && self.reply.rendered == 0 {
            self.shots.missed(capture);
        }
        self.sample(counts)?;
        self.accepted();
        if targets.is_some() && self.flags & 8 != 0 {
            self.wait_frame()?;
            self.delivered &= self.reply.gpu_serial == self.reply.submitted
                && self.reply.drawn == counts.map(|n| n as u32);
        }
        if self.reply.failures > 0 {
            return Err(format!("图形校验报告 {} 项异常", self.reply.failures));
        }
        Ok(())
    }

    pub(super) fn wait_frame(&mut self) -> Result<(), String> {
        let until = Instant::now() + Duration::from_secs(10);
        while self.reply.completed < self.reply.submitted {
            if Instant::now() > until {
                return Err("等待本机帧完成超时".into());
            }
            std::thread::yield_now();
            self.poll()?;
        }
        Ok(())
    }
}
