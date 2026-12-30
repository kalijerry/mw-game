//! 显卡计时：一帧里每个绘制步骤用了多久，画了多少顶点、三角形和像素。
//!
//! 用法是“打点”：每做完一步写一句 `mark(encoder, "名字")`，从上一个点到这个点的时间就记在这个名字下。
//! 新增步骤不用改这里。帧头由 [`GpuTimer::begin`] 写，最后一步由 [`GpuTimer::end`] 写。
//!
//! 四份查询与回读缓冲轮换，不阻塞主线程，结果晚两三帧可用。在 Metal 上把 `resolve_query_set`
//! 延后到采样命令缓冲完成后执行，避开 Apple Silicon Metal 4 同缓冲解析读到 0 的问题。
//! 显卡或驱动不支持时间戳时 [`GpuTimer::new`] 返回 `None`；不支持在通道内写时间戳时只有整帧耗时。
//!
//! 数量统计（[`PassCounts`]）默认关，只在分析时打开：它会拖慢画面，不能和耗时一起测。

use slots::{SlotRing, SlotState, SLOTS};
use std::cell::RefCell;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use wgpu::*;

mod parts;
mod readback;
mod slots;
#[cfg(test)]
mod tests;
mod timeline;

pub use parts::{PassCounts, PassTime};

/// 一帧最多多少个时间戳，含帧头。超出的步骤并进最后一步。
const STAMPS: u32 = 48;
/// 一帧最多多少段数量统计；一个步骤可以有好几段，例如分几个通道画的阴影。
const COUNTERS: u32 = 48;
const STAMP_BYTES: u64 = STAMPS as u64 * 8;
/// 解析查询的目标偏移必须按 256 对齐。
const COUNT_AT: u64 = STAMP_BYTES.next_multiple_of(QUERY_RESOLVE_BUFFER_ALIGNMENT);
const COUNT_BYTES: u64 = 3 * 8;
const BYTES: u64 = COUNT_AT + COUNTERS as u64 * COUNT_BYTES;
/// 每个槽位在 `resolve` 缓冲中的步长，按 256 字节对齐以便多槽同帧解析。
const SLOT_BYTES: u64 = BYTES.next_multiple_of(QUERY_RESOLVE_BUFFER_ALIGNMENT);

pub const FEATURES: Features =
    Features::TIMESTAMP_QUERY.union(Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);

/// 一帧里打过的点。`names[i]` 是第 `i + 1` 个时间戳之前那一步。
#[derive(Clone, Default)]
struct Log {
    names: Vec<&'static str>,
    /// 每段数量统计属于第几步。
    counted: Vec<usize>,
    /// 有一段统计还没结束。
    open: bool,
    /// 提交前的时刻，录制用的时间；没在录制时为 0。
    sent: u64,
}

pub struct GpuTimer {
    stamps: [QuerySet; SLOTS],
    counters: Option<[QuerySet; SLOTS]>,
    counting: bool,
    resolve: Buffer,
    read: [Buffer; SLOTS],
    /// Metal 上用 1×1 通道的 `timestamp_writes` 采帧首/帧尾时间戳，绕开 `write_timestamp` 读到 0。
    stamp_view: Option<TextureView>,
    ring: SlotRing,
    active: Option<usize>,
    pending_submit: Option<usize>,
    done: [Arc<AtomicBool>; SLOTS],
    ready: [Arc<AtomicBool>; SLOTS],
    logs: [Log; SLOTS],
    stamp_counts: [u32; SLOTS],
    period_ns: f32,
    /// 设备支持在渲染通道内写时间戳。
    parts: bool,
    /// Metal 上延后到采样命令缓冲完成后再解析查询，避开同缓冲 `resolveCounters` 返回 0。
    defer_resolve: bool,
    /// 录制通道时只借得到共享引用，所以放在单元格里。
    log: RefCell<Log>,
    last: Option<Reading>,
    laps: RefCell<timeline::Laps>,
    timeline: timeline::Timeline,
}

/// 一帧的结果。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub total_ms: f32,
    /// 按绘制顺序；同名步骤已合并。不支持分段时为空。
    pub passes: Vec<PassTime>,
}

impl GpuTimer {
    pub fn new(device: &Device, queue: &Queue, backend: Backend) -> Option<Self> {
        let has = |f| device.features().contains(f);
        has(FEATURES).then(|| {
            let buffer = |label, size, usage| {
                device.create_buffer(&BufferDescriptor {
                    label: Some(label),
                    size,
                    usage,
                    mapped_at_creation: false,
                })
            };
            let set = |label, ty, count| {
                device.create_query_set(&QuerySetDescriptor {
                    label: Some(label),
                    ty,
                    count,
                })
            };
            // DX12 不管要哪几项都写回全部 11 项，图形库按要的项数算步长，读出来会错位。
            let countable = backend != Backend::Dx12 && has(Features::PIPELINE_STATISTICS_QUERY);
            let counters = countable.then(|| {
                let types = PipelineStatisticsTypes::VERTEX_SHADER_INVOCATIONS
                    | PipelineStatisticsTypes::CLIPPER_PRIMITIVES_OUT
                    | PipelineStatisticsTypes::FRAGMENT_SHADER_INVOCATIONS;
                std::array::from_fn(|_| {
                    set(
                        "gpu-counters",
                        QueryType::PipelineStatistics(types),
                        COUNTERS,
                    )
                })
            });
            let defer_resolve = backend == Backend::Metal;
            let stamp_view = defer_resolve.then(|| {
                device
                    .create_texture(&TextureDescriptor {
                        label: Some("gpu-timer-stamp"),
                        size: Extent3d {
                            width: 1,
                            height: 1,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: TextureDimension::D2,
                        format: TextureFormat::Rgba8Unorm,
                        usage: TextureUsages::RENDER_ATTACHMENT,
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            });
            Self {
                stamps: std::array::from_fn(|_| set("gpu-timer", QueryType::Timestamp, STAMPS)),
                counters,
                counting: false,
                resolve: buffer(
                    "gpu-timer-resolve",
                    SLOT_BYTES * SLOTS as u64,
                    BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
                ),
                read: std::array::from_fn(|_| {
                    buffer(
                        "gpu-timer-read",
                        BYTES,
                        BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                    )
                }),
                stamp_view,
                ring: SlotRing::default(),
                active: None,
                pending_submit: None,
                done: Default::default(),
                ready: Default::default(),
                logs: Default::default(),
                stamp_counts: [0; SLOTS],
                period_ns: queue.get_timestamp_period(),
                parts: has(Features::TIMESTAMP_QUERY_INSIDE_PASSES),
                defer_resolve,
                log: RefCell::default(),
                last: None,
                laps: RefCell::default(),
                timeline: Default::default(),
            }
        })
    }

    /// 最近取回的一帧。
    pub fn last(&self) -> Option<&Reading> {
        self.last.as_ref()
    }

    /// 消耗一帧的读数，离屏跑分用来拒绝过期样本。
    pub(crate) fn take_last(&mut self) -> Option<Reading> {
        self.last.take()
    }

    /// 开关数量统计，返回现在是否在统计。
    pub fn set_counting(&mut self, on: bool) -> bool {
        self.counting = on && self.parts && self.counters.is_some();
        self.counting
    }

    /// 开始一帧计时；若存在已完成 GPU 执行的延后槽位，先在当前命令编码器里解析它们。
    pub fn begin(&mut self, encoder: &mut CommandEncoder) {
        *self.log.borrow_mut() = Log::default();
        self.laps.borrow_mut().start();
        if self.defer_resolve {
            self.encode_done_resolves(encoder);
        }
        self.active = self.ring.acquire();
        if let Some(slot) = self.active {
            self.write_boundary(encoder, slot, Some(0), None);
        }
    }

    /// 记下刚做完的一步，取得它的时间戳编号。留一个给 [`Self::end`]。
    fn step(&self, name: &'static str) -> Option<(usize, u32)> {
        self.laps.borrow_mut().lap(name);
        let slot = self.active?;
        let mut log = self.log.borrow_mut();
        debug_assert!(!log.open, "先结束数量统计再打点");
        if !self.parts || log.names.len() as u32 + 2 >= STAMPS {
            return None;
        }
        log.names.push(name);
        Some((slot, log.names.len() as u32))
    }

    /// 在通道之外打点：上一个点以来的耗时归 `name`。
    pub fn mark(&self, encoder: &mut CommandEncoder, name: &'static str) {
        if let Some((slot, i)) = self.step(name) {
            encoder.write_timestamp(&self.stamps[slot], i);
        }
    }

    /// 在渲染通道内打点。正在统计数量时先结束这一段。
    pub fn mark_pass(&self, pass: &mut RenderPass<'_>, name: &'static str) {
        self.close(pass);
        if let Some((slot, i)) = self.step(name) {
            pass.write_timestamp(&self.stamps[slot], i);
        }
    }

    /// 从这里开始统计数量，归给下一个打点的步骤。没打开统计时什么也不做。
    pub fn open(&self, pass: &mut RenderPass<'_>) {
        let Some(slot) = self.active else { return };
        let Some(sets) = self.counters.as_ref().filter(|_| self.counting) else {
            return;
        };
        let mut log = self.log.borrow_mut();
        if log.open || log.counted.len() as u32 >= COUNTERS {
            return;
        }
        pass.begin_pipeline_statistics_query(&sets[slot], log.counted.len() as u32);
        let step = log.names.len();
        log.counted.push(step);
        log.open = true;
    }

    /// 结束一段数量统计。通道结束前必须调用；没开过时什么也不做。
    pub fn close(&self, pass: &mut RenderPass<'_>) {
        let mut log = self.log.borrow_mut();
        if std::mem::take(&mut log.open) {
            pass.end_pipeline_statistics_query();
        }
    }

    /// 写结束时间戳（最后一步叫 `name`）；非延后模式下同时把结果解析到当前回读槽。
    pub fn end(&mut self, encoder: &mut CommandEncoder, name: &'static str) {
        let Some(slot) = self.active.take() else {
            return;
        };
        let log = self.log.get_mut();
        log.names.push(name);
        if mw_trace::recording() {
            log.sent = mw_trace::now_ns();
        }
        let stamps = log.names.len() as u32 + 1;
        self.logs[slot] = std::mem::take(log);
        self.stamp_counts[slot] = stamps;
        self.write_boundary(encoder, slot, None, Some(stamps - 1));
        if self.defer_resolve {
            self.pending_submit = Some(slot);
        } else {
            self.encode_resolve(encoder, slot);
            self.ring.set(slot, SlotState::Resolving);
        }
    }
}
