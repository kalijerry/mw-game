//! 一帧绘制里各阶段的 CPU 耗时。

use std::time::Duration;

/// 最近一帧 `draw` 里各阶段的耗时（毫秒），用来找帧时间里没被别处计到的部分。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawTimes {
    /// 帧生成开始前等空闲贴图槽。
    pub slot_wait: f32,
    /// 提交前等呈现线程把前一批的铺图命令排入队列。
    pub turn_wait: f32,
    /// 同步路径向显示表面要下一张图。帧生成的取图在呈现线程上单独打点。
    pub acquire: f32,
    /// 记录场景绘制命令。
    pub scene: f32,
    /// 界面：网格化、上传、记录。
    pub hud: f32,
    /// 整理命令缓冲并提交给显卡队列。
    pub submit: f32,
    /// 直接呈现或窗口提交线程呈现。帧生成的呈现在呈现线程上单独打点。
    pub present: f32,
    /// 场景和界面里再细分的耗时，已含在 `scene` 与 `hud` 里，不计入 [`Self::total`]。
    pub detail: DrawDetail,
}

/// 区块准备与界面绘制的细分耗时（毫秒）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawDetail {
    /// 遍历区块并做视锥剔除。
    pub cull: f32,
    /// 按距离和缓冲页排序。
    pub sort: f32,
    /// 组装绘制条目和批计划。
    pub batch: f32,
    /// 写入原点与间接绘制缓冲。
    pub write: f32,
    /// 界面图形转成三角网格。
    pub hud_mesh: f32,
    /// 上传界面网格。
    pub hud_upload: f32,
    /// 记录界面绘制命令。
    pub hud_record: f32,
}

impl DrawDetail {
    pub(crate) fn of(prepare: [Duration; 4], hud: [Duration; 3]) -> Self {
        let ms = |d: Duration| d.as_secs_f32() * 1000.;
        Self {
            cull: ms(prepare[0]),
            sort: ms(prepare[1]),
            batch: ms(prepare[2]),
            write: ms(prepare[3]),
            hud_mesh: ms(hud[0]),
            hud_upload: ms(hud[1]),
            hud_record: ms(hud[2]),
        }
    }

    /// 区块准备阶段的合计。
    pub fn prepare(&self) -> f32 {
        self.cull + self.sort + self.batch + self.write
    }
}

impl DrawTimes {
    pub(crate) fn of(d: [Duration; 5], wait: [Duration; 2], detail: DrawDetail) -> Self {
        let ms = |i: usize| d[i].as_secs_f32() * 1000.;
        Self {
            slot_wait: wait[0].as_secs_f32() * 1000.,
            turn_wait: wait[1].as_secs_f32() * 1000.,
            acquire: ms(0),
            scene: ms(1),
            hud: ms(2),
            submit: ms(3),
            present: ms(4),
            detail,
        }
    }

    pub fn total(&self) -> f32 {
        self.slot_wait
            + self.turn_wait
            + self.acquire
            + self.scene
            + self.hud
            + self.submit
            + self.present
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_times_convert_to_milliseconds_and_add_up() {
        let us = Duration::from_micros;
        let detail = DrawDetail::of([us(100), us(200), us(300), us(50)], [us(20); 3]);
        let t = DrawTimes::of(
            [us(500), us(1000), us(250), us(250), us(2000)],
            [us(125), us(375)],
            detail,
        );
        assert_eq!((t.slot_wait, t.turn_wait), (0.125, 0.375));
        assert_eq!(
            (t.acquire, t.scene, t.hud, t.submit, t.present),
            (0.5, 1., 0.25, 0.25, 2.)
        );
        assert!((t.total() - 4.5).abs() < 1e-6, "细分不重复计入合计");
        assert!((t.detail.prepare() - 0.65).abs() < 1e-6);
    }
}
