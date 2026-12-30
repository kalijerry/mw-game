//! 上一两帧里一样东西有没有露出来，水面用它：画的时候套一个遮挡查询，结果晚几帧读回，不阻塞。
//! 连着几帧一个像素都没露出时，它的倒影可以不画；它自己仍然照画，刚露出来就能知道。
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::Arc;
use wgpu::*;

const SLOTS: usize = 3;
/// 连续这么多个结果都是零才算被挡住。
const HOLD: u32 = 4;
const BYTES: u64 = 8;
const IDLE: u8 = 0;
const PENDING: u8 = 1;
const READY: u8 = 2;
const FAILED: u8 = 3;
const DISCARDED: u8 = 4;

fn read_buffer(device: &Device) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("sky probe read"),
        size: BYTES,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// 连续多少个结果被挡住。
#[derive(Default)]
struct Streak(u32);

impl Streak {
    /// 记一个结果（通过深度测试的采样数），返回现在是否算被挡住。
    fn push(&mut self, samples: u64) -> bool {
        self.0 = if samples == 0 {
            self.0.saturating_add(1)
        } else {
            0
        };
        self.hidden()
    }

    fn hidden(&self) -> bool {
        self.0 >= HOLD
    }
}

struct Slot {
    read: Buffer,
    state: Arc<AtomicU8>,
}

/// 回调也可能随未提交的命令一起丢弃。让这两条路径都归还槽位。
struct Mapping {
    state: Arc<AtomicU8>,
    outcome: u8,
}

impl Mapping {
    fn new(state: &Arc<AtomicU8>) -> Self {
        state.store(PENDING, Ordering::Relaxed);
        Self {
            state: state.clone(),
            outcome: DISCARDED,
        }
    }

    fn complete(mut self, result: Result<(), BufferAsyncError>) {
        self.outcome = if result.is_ok() { READY } else { FAILED };
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        self.state.store(self.outcome, Ordering::Release);
    }
}

pub(super) struct SkyProbe {
    set: QuerySet,
    resolve: Buffer,
    slots: [Slot; SLOTS],
    next: AtomicUsize,
    streak: Streak,
    /// 这一帧真的画了查询。
    drawn: AtomicBool,
}

impl SkyProbe {
    pub fn new(device: &Device) -> Self {
        Self {
            set: device.create_query_set(&QuerySetDescriptor {
                label: Some("sky probe"),
                ty: QueryType::Occlusion,
                count: 1,
            }),
            resolve: device.create_buffer(&BufferDescriptor {
                label: Some("sky probe resolve"),
                size: BYTES,
                usage: BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            slots: std::array::from_fn(|_| Slot {
                read: read_buffer(device),
                state: Default::default(),
            }),
            next: AtomicUsize::new(0),
            streak: Streak::default(),
            drawn: AtomicBool::new(false),
        }
    }

    /// 是否还有已登记的映射，供场景统一推进回调。
    pub fn pending(&self) -> bool {
        self.slots
            .iter()
            .any(|slot| slot.state.load(Ordering::Acquire) == PENDING)
    }

    /// 取走已到的结果。一个较早的映射未完成时，后面的先留着。
    pub fn begin_frame(&mut self, device: &Device) -> bool {
        *self.drawn.get_mut() = false;
        for i in 0..SLOTS {
            let slot = &mut self.slots[(*self.next.get_mut() + i) % SLOTS];
            match slot.state.load(Ordering::Acquire) {
                IDLE => continue,
                PENDING => break,
                READY => {
                    let view = slot.read.slice(..).get_mapped_range();
                    let samples = u64::from_le_bytes(view[..8].try_into().unwrap());
                    drop(view);
                    slot.read.unmap();
                    self.streak.push(samples);
                }
                FAILED => {
                    // 映射报错后原缓冲的映射范围可能仍被占用。
                    slot.read = read_buffer(device);
                    self.streak = Streak::default();
                }
                DISCARDED => self.streak = Streak::default(),
                _ => unreachable!(),
            }
            slot.state.store(IDLE, Ordering::Relaxed);
        }
        self.streak.hidden()
    }

    /// 本帧的渲染通道要带上的查询集。
    pub fn set(&self) -> Option<&QuerySet> {
        let slot = &self.slots[self.next.load(Ordering::Relaxed)];
        (slot.state.load(Ordering::Acquire) == IDLE).then_some(&self.set)
    }

    /// 在带着 [`Self::set`] 的通道里画它。
    pub fn around(&self, pass: &mut RenderPass<'_>, draw: impl FnOnce(&mut RenderPass<'_>)) {
        let armed = self.set().is_some();
        if armed {
            pass.begin_occlusion_query(0);
        }
        draw(pass);
        if armed {
            pass.end_occlusion_query();
            self.drawn.store(true, Ordering::Relaxed);
        }
    }

    /// 通道结束后复制结果并为提交登记映射。返回本帧有没有可解析的查询。
    pub fn resolve(&self, encoder: &mut CommandEncoder) -> bool {
        if !self.drawn.swap(false, Ordering::Relaxed) {
            return false;
        }
        let next = self.next.load(Ordering::Relaxed);
        let slot = &self.slots[next];
        encoder.resolve_query_set(&self.set, 0..1, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &slot.read, 0, BYTES);
        let mapping = Mapping::new(&slot.state);
        encoder.map_buffer_on_submit(&slot.read, MapMode::Read, .., move |r| mapping.complete(r));
        self.next.store((next + 1) % SLOTS, Ordering::Relaxed);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_needs_several_empty_results_and_ends_at_once() {
        let mut s = Streak::default();
        for _ in 1..HOLD {
            assert!(!s.push(0));
        }
        assert!(s.push(0));
        assert!(!s.push(1));
        assert!(!s.push(0));
    }

    #[test]
    fn mapping_distinguishes_dropped_commands_and_mapping_errors() {
        let state = Arc::new(AtomicU8::new(IDLE));
        let mapping = Mapping::new(&state);
        assert_eq!(state.load(Ordering::Relaxed), PENDING);
        drop(mapping);
        assert_eq!(state.load(Ordering::Relaxed), DISCARDED);

        Mapping::new(&state).complete(Err(BufferAsyncError));
        assert_eq!(state.load(Ordering::Relaxed), FAILED);

        Mapping::new(&state).complete(Ok(()));
        assert_eq!(state.load(Ordering::Relaxed), READY);
    }
}
