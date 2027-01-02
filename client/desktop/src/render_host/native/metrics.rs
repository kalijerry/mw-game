//! 显式启用测量时导出分项。完成时间标注所属 GPU 提交，不能按行号和 CPU 样本配对。
use super::{HostPassTime, Native, Reply};
use std::{
    fs::File,
    io::{BufWriter, Write},
};

const STEPS: [&str; 8] = [
    "visibility",
    "visibleTiles",
    "sunlight",
    "sky",
    "terrain",
    "transparent",
    "hand",
    "interface",
];
pub(super) fn passes(r: &Reply) -> Vec<HostPassTime> {
    STEPS
        .into_iter()
        .zip(r.steps)
        .filter(|(_, ms)| *ms > 0.)
        .map(|(name, ms)| HostPassTime { name, ms })
        .collect()
}

pub(super) struct Metrics {
    out: Option<BufWriter<File>>,
    pub pack: f32,
}
impl Metrics {
    pub fn new() -> Result<Self, String> {
        let mut out = None;
        if let Some(path) = std::env::var_os("MW_NATIVE_METRICS") {
            let mut w = BufWriter::new(
                File::create_new(&path).map_err(|e| format!("无法创建测量文件 {path:?}，{e}"))?,
            );
            writeln!(w,"serial,frame,world,sequence,resident,opaque_rows,transparent_rows,static_bytes,dynamic_bytes,upload_bytes,device_bytes,pack_ms,scene_ms,hud_ms,upload_ms,wait_ms,submit_ms,gpu_serial,gpu_frame,gpu_world,gpu_ms,left_tiles,right_tiles,left_groups,right_groups,errors,acquire_ms,present_ms,graph_ms,plan_ms,rendered,{}",STEPS.join(",")).map_err(|e|e.to_string())?;
            out = Some(w);
        }
        Ok(Self { out, pack: 0. })
    }
}

impl Native {
    pub(super) fn sample(&mut self, counts: [f32; 2]) -> Result<(), String> {
        let pack = std::mem::take(&mut self.metrics.pack);
        let r = self.reply;
        // CPU 时间属于当前提交，GPU 时间由 gpu_serial 标识。计划重装可能包含
        // 等待，不将分项相加。未成功出图时不沿用上一帧的分项。
        let us = |ms: f32| {
            if r.rendered != 0 {
                (ms * 1000.).round() as u64
            } else {
                0
            }
        };
        crate::probe::render_samples(&[
            ("native.rendered", u64::from(r.rendered)),
            ("native.pack_us", (pack * 1000.).round() as u64),
            ("native.wait_us", us(r.wait_ms)),
            ("native.acquire_us", us(r.acquire_ms)),
            ("native.upload_us", us(r.upload_ms)),
            ("native.plan_us", us(r.plan_ms)),
            ("native.graph_us", us(r.graph_ms)),
            ("native.present_us", us(r.present_ms)),
            ("native.submit_total_us", us(r.submit_ms)),
            ("native.frame", r.frame),
            ("native.world", r.world),
            ("native.serial", r.submitted),
            ("native.sequence", r.sequence),
            ("native.gpu_frame", r.gpu_frame),
            ("native.gpu_world", r.gpu_world),
            ("native.gpu_serial", r.gpu_serial),
            ("native.gpu_left_groups", u64::from(r.groups[0])),
            ("native.gpu_right_groups", u64::from(r.groups[1])),
            ("native.sample_enabled", u64::from(r.flags & 16 != 0)),
            ("native.device_bytes", r.gpu_bytes),
            ("native.validation_issues", u64::from(r.failures)),
            ("native.left_tiles", u64::from(r.tiles[0])),
            ("native.right_tiles", u64::from(r.tiles[1])),
            ("native.static_bytes", self.world.geometry.static_bytes),
            ("native.upload_bytes", r.upload),
        ]);
        let Some(w) = &mut self.metrics.out else {
            return Ok(());
        };
        let g = &self.world.geometry;
        let result = (|| -> std::io::Result<()> {
            write!(
                w,
                "{},{},{},{},{},{},{},{},{},{},{},",
                r.submitted,
                r.frame,
                r.world,
                r.sequence,
                self.world.resident(),
                counts[0],
                counts[1],
                g.static_bytes,
                g.moving_bytes,
                r.upload,
                r.gpu_bytes
            )?;
            write!(
                w,
                "{pack},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                self.times.scene,
                self.times.hud,
                r.upload_ms,
                r.wait_ms,
                r.submit_ms,
                r.gpu_serial,
                r.gpu_frame,
                r.gpu_world,
                r.gpu_ms,
                r.tiles[0],
                r.tiles[1],
                r.groups[0],
                r.groups[1],
                r.failures
            )?;
            write!(
                w,
                ",{},{},{},{},{}",
                r.acquire_ms, r.present_ms, r.graph_ms, r.plan_ms, r.rendered
            )?;
            for pass in r.steps {
                write!(w, ",{pass}")?;
            }
            writeln!(w)?;
            if r.submitted.is_multiple_of(32) {
                w.flush()?;
            }
            Ok(())
        })();
        result.map_err(|e| e.to_string())
    }
}

impl super::world::World {
    /// 主世界驻留的区块网格数，不含附属空间。
    pub fn resident(&self) -> usize {
        // Key 按空间再按坐标排序。主世界的 None 全在前面，附属空间只占末尾。
        // 没有附属空间时只检查最后一项，无需每帧扫描全部驻留网格。
        let extra = self
            .meshes
            .keys()
            .rev()
            .take_while(|k| k.0.is_some())
            .count();
        self.meshes.len() - extra
    }
}
