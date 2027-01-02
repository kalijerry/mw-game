//! 一个世界持有一份场景清单。预热、不可见节拍、正常绘制和基准共用提交顺序。
use super::RenderHost;
use glam::DVec3;
use mw_play::{FrameOutput, VoxelGame};
use mw_scene::{
    delivery::{tape::Recorder, Camera, Catalog, Changes, History, Picture, Receipt, Stamp},
    scene::Frame,
    voxel::{ChunkMesh, Frustum},
};
use std::{
    fs::File,
    io::{self, BufWriter},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

type FileRecorder = Recorder<BufWriter<File>>;

#[derive(Default)]
pub(crate) struct Feed {
    world: u64,
    dimension: String,
    catalog: Catalog,
    accepted: Stamp,
    history: History,
    pub(crate) weather: Option<mw_scene::voxel::sky::Weather>,
    recorder: Option<FileRecorder>,
    recorded_tiles: Option<u64>,
}

impl Feed {
    fn begin(&mut self, dimension: &str) {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if self.world != 0 && self.dimension == dimension {
            return;
        }
        if self.world == 0 {
            if let Some(path) = std::env::var_os("MW_SCENE_CAPTURE") {
                match File::create_new(path).and_then(|f| Recorder::new(BufWriter::new(f))) {
                    Ok(writer) => self.recorder = Some(writer),
                    Err(e) => eprintln!("未开始场景采集，{e}"),
                }
            }
        }
        self.world = NEXT.fetch_add(1, Ordering::Relaxed);
        self.dimension = dimension.to_owned();
        self.history.invalidate();
    }

    fn record(
        recorder: &mut Option<FileRecorder>,
        f: impl FnOnce(&mut FileRecorder) -> io::Result<()>,
    ) {
        if let Some(Err(e)) = recorder.as_mut().map(f) {
            eprintln!("停止场景采集，{e}");
            *recorder = None;
        }
    }

    pub(crate) fn upload(
        &mut self,
        host: &mut dyn RenderHost,
        game: &mut VoxelGame,
        out: &mut FrameOutput,
        done: impl FnOnce(&mut VoxelGame, &mut dyn RenderHost, &[ChunkMesh]),
    ) -> Result<(), String> {
        let eye = out.camera.eye;
        crate::probe::timed("upload.aux", || host.prepare_aux(game, out));
        let changes = crate::probe::timed("upload.extract", || {
            crate::voxel_view::extract(game, out, host.sight())
        });
        self.deliver(host, game, eye, changes, done)
    }

    pub(crate) fn deliver(
        &mut self,
        host: &mut dyn RenderHost,
        game: &mut VoxelGame,
        eye: DVec3,
        changes: Changes,
        done: impl FnOnce(&mut VoxelGame, &mut dyn RenderHost, &[ChunkMesh]),
    ) -> Result<(), String> {
        self.begin(game.active_dimension().as_str());
        host.origin(eye);
        if self.recorder.is_some() {
            if let Some((source, tiles)) = host.world_tiles() {
                if self.recorded_tiles != Some(source) {
                    Self::record(&mut self.recorder, |w| w.materials(source, tiles));
                    self.recorded_tiles = Some(source);
                }
            }
        }
        let ack = self.accepted;
        let mut done = Some(done);
        mw_telemetry::trace::zone!("upload.batch", changes.meshes.len());
        // `upload.catalog` 含下面两段，减掉它们才是清单自己的开销。
        let ok = crate::probe::timed("upload.catalog", || {
            self.catalog.publish(self.world, changes, |batch| {
                Self::record(&mut self.recorder, |w| w.resources(batch));
                let follows = batch.full
                    || (ack.world == batch.stamp.world && ack.sequence + 1 == batch.stamp.sequence);
                let accepted = follows
                    && crate::probe::timed("upload.apply", || host.apply_resources(eye, batch));
                if accepted {
                    let done = done.take().unwrap();
                    crate::probe::timed("upload.diag", || done(game, host, &batch.changes.meshes));
                }
                accepted
            })
        });
        if !ok {
            self.history.invalidate();
            // 正常路径不生成全量副本。失败后重放最新清单，不重复模拟。
            crate::probe::timed("upload.snapshot", || {
                let snapshot = self.catalog.snapshot();
                if !host.apply_resources(eye, &snapshot) {
                    return Err("渲染宿主未能接收场景快照".to_owned());
                }
                done.unwrap()(game, host, &snapshot.changes.meshes);
                Ok(())
            })?;
        }
        self.accepted = self.catalog.stamp();
        Ok(())
    }

    pub(crate) fn skip(&mut self) {
        self.history.invalidate();
    }

    /// 异步窗口只交付画面。基准使用同步入口，绘制后立即核对相同目标集合。
    pub(crate) fn draw(
        &mut self,
        host: &mut dyn RenderHost,
        out: &FrameOutput,
        frame: &Frame<'_>,
        dt: f32,
        window: WindowDraw<'_>,
    ) -> Result<Receipt, String> {
        let view = Camera::drawn(frame, host.origin(frame.eye), host.render_size().0);
        let mut moment = self.history.prepare(
            self.accepted,
            view,
            &out.environment,
            frame.seconds,
            dt,
            host.time_of_day(),
        );
        if let Some(w) = self.weather.take() {
            moment.visual_weather = w;
        }
        let picture = Picture {
            moment: &moment,
            actors: &out.actors,
            scene: frame,
        };
        let targets = window.targets;
        self.history.invalidate();
        host.submit_picture(&picture, window)?;
        self.history.submitted(&moment);
        let receipt = Receipt {
            resources: moment.resources,
            frame: moment.frame,
            capabilities: host.scene_capabilities(),
            coverage: targets.and_then(|(keys, frustum)| host.coverage(keys, frustum)),
        };
        Self::record(&mut self.recorder, |w| w.frame(&picture, receipt));
        Ok(receipt)
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        if let Some(w) = self.recorder.take() {
            if let Err(e) = w.finish() {
                eprintln!("场景采集未完整写入，{e}");
            }
        }
    }
}

pub(crate) struct WindowDraw<'a> {
    pub ctx: &'a egui::Context,
    pub full: egui::FullOutput,
    pub shot: Option<&'a Path>,
    pub targets: Option<(&'a [[i64; 3]], &'a Frustum)>,
}
