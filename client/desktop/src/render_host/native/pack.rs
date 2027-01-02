//! 区块顶点直通打包与有界后台线程池。纯安全 Rust，支持环境变量回退到串行。
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Condvar, Mutex,
    },
    thread::{self, JoinHandle},
};

/// 常驻线程池（`pack_owned`）的并行阈值；无每帧创建线程开销。
pub(super) const OWNED_PARALLEL_MIN_VERTS: usize = 16_384;
/// 借用路径（`std::thread::scope`）的并行阈值；常规小帧直通串行，避免 Windows 线程创建开销盖过收益。
pub(super) const BORROWED_PARALLEL_MIN_VERTS: usize = 65_536;

/// 预打包后的区块双层网格数据。仅光照更新时省略索引克隆。
pub(super) struct PackedChunk {
    pub vertices: [Vec<u32>; 2],
    pub indices: [Option<Vec<u32>>; 2],
}

/// 将单个 [`ChunkVertex`] 按小端布局直接编码为 5 个 32 位字，与 `to_bytes()` 逐位一致。
#[inline]
pub(super) fn pack_vertex(v: &ChunkVertex) -> [u32; 5] {
    let w3 = u32::from_le_bytes([v.normal, v.u, v.v, (v.ao & 3) | (v.flags << 2)]);
    let tile = v.tile.to_le_bytes();
    let w4 = u32::from_le_bytes([tile[0], tile[1], v.block_light, v.sky_light]);
    [
        v.pos[0].to_bits(),
        v.pos[1].to_bits(),
        v.pos[2].to_bits(),
        w3,
        w4,
    ]
}

fn pack_slice(vertices: &[ChunkVertex], out: &mut [u32]) {
    debug_assert_eq!(vertices.len() * 5, out.len());
    for (v, dst) in vertices.iter().zip(out.chunks_exact_mut(5)) {
        dst.copy_from_slice(&pack_vertex(v));
    }
}

/// 将单个网格层直接打包为 32 位字数组。
pub(super) fn pack_part(part: &MeshPart) -> Vec<u32> {
    if part.vertices.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u32; part.vertices.len() * 5];
    pack_slice(&part.vertices, &mut out);
    out
}

fn pack_part_parallel(part: &MeshPart, threads: usize) -> Vec<u32> {
    let count = part.vertices.len();
    let workers = threads.min(count.div_ceil(1024)).max(1);
    if workers <= 1 || count < BORROWED_PARALLEL_MIN_VERTS {
        return pack_part(part);
    }
    let chunk_verts = count.div_ceil(workers);
    let mut out = vec![0u32; count * 5];
    thread::scope(|s| {
        for (src, dst) in part
            .vertices
            .chunks(chunk_verts)
            .zip(out.chunks_mut(chunk_verts * 5))
        {
            s.spawn(move || pack_slice(src, dst));
        }
    });
    out
}

/// 打包一个区块的两层网格；`need_indices` 为假时跳过索引克隆以加速仅光照更新。
pub(super) fn pack_chunk(mesh: &ChunkMesh, need_indices: bool) -> PackedChunk {
    let parts = [&mesh.opaque, &mesh.translucent];
    PackedChunk {
        vertices: parts.map(pack_part),
        indices: parts.map(|p| (need_indices && !p.is_empty()).then(|| p.indices.clone())),
    }
}

fn pack_chunk_parallel(mesh: &ChunkMesh, need_indices: bool, threads: usize) -> PackedChunk {
    let parts = [&mesh.opaque, &mesh.translucent];
    PackedChunk {
        vertices: parts.map(|p| pack_part_parallel(p, threads)),
        indices: parts.map(|p| (need_indices && !p.is_empty()).then(|| p.indices.clone())),
    }
}

struct OwnedJob {
    items: Vec<Mutex<Option<(ChunkMesh, bool)>>>,
    results: Vec<Mutex<Option<(ChunkMesh, PackedChunk)>>>,
    next: AtomicUsize,
    remaining: AtomicUsize,
    done_mu: Mutex<()>,
    done_cv: Condvar,
}

impl OwnedJob {
    fn work(&self) {
        loop {
            let idx = self.next.fetch_add(1, Ordering::Relaxed);
            let Some(slot) = self.items.get(idx) else {
                break;
            };
            let Some((mesh, need_indices)) = slot.lock().unwrap().take() else {
                continue;
            };
            let packed = pack_chunk(&mesh, need_indices);
            *self.results[idx].lock().unwrap() = Some((mesh, packed));
            if self.remaining.fetch_sub(1, Ordering::Release) == 1 {
                let _g = self.done_mu.lock().unwrap();
                self.done_cv.notify_one();
            }
        }
    }
}

#[derive(Default)]
struct PoolState {
    generation: u64,
    job: Option<Arc<OwnedJob>>,
    shutdown: bool,
}

struct WorkerPool {
    shared: Arc<(Mutex<PoolState>, Condvar)>,
    handles: Vec<JoinHandle<()>>,
}

impl WorkerPool {
    fn spawn(workers: usize) -> Self {
        let shared = Arc::new((Mutex::new(PoolState::default()), Condvar::new()));
        let handles = (0..workers)
            .map(|i| Self::spawn_one(i, Arc::clone(&shared)))
            .collect();
        Self { shared, handles }
    }
    fn spawn_one(i: usize, shared: Arc<(Mutex<PoolState>, Condvar)>) -> JoinHandle<()> {
        thread::Builder::new()
            .name(format!("mw-native-pack-{i}"))
            .spawn(move || {
                let mut seen = 0u64;
                loop {
                    let mut st = shared.0.lock().unwrap();
                    while !st.shutdown && st.generation == seen {
                        st = shared.1.wait(st).unwrap();
                    }
                    if st.shutdown {
                        break;
                    }
                    seen = st.generation;
                    let job = st.job.clone();
                    drop(st);
                    if let Some(job) = job {
                        job.work();
                    }
                }
            })
            .expect("无法启动网格打包工作线程")
    }

    fn dispatch(&self, job: Arc<OwnedJob>) {
        {
            let mut st = self.shared.0.lock().unwrap();
            st.job = Some(Arc::clone(&job));
            st.generation = st.generation.wrapping_add(1);
            self.shared.1.notify_all();
        }
        job.work();
        let mut g = job.done_mu.lock().unwrap();
        while job.remaining.load(Ordering::Acquire) > 0 {
            g = job.done_cv.wait(g).unwrap();
        }
        drop(g);
        self.shared.0.lock().unwrap().job = None;
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        {
            let mut st = self.shared.0.lock().unwrap();
            st.shutdown = true;
            st.job = None;
            self.shared.1.notify_all();
        }
        for h in self.handles.drain(..) {
            let _ = h.join();
        }
    }
}

/// 有界网格打包器。单线程时不创建工作线程，空闲时阻塞在条件变量上。
pub(super) struct Packer {
    threads: usize,
    pool: Option<WorkerPool>,
}

impl Packer {
    pub fn new(threads: usize) -> Self {
        Self {
            threads: threads.clamp(1, 8),
            pool: None,
        }
    }

    /// 读取 `MW_NATIVE_PACK_THREADS`：`0`/`1` 为串行回退，未设时按逻辑核数的一半并限制在 1..=4。
    pub fn from_env() -> Self {
        let threads = match std::env::var("MW_NATIVE_PACK_THREADS").ok().as_deref() {
            Some("0") | Some("1") => 1,
            Some(raw) if !raw.is_empty() && raw != "auto" => raw.parse::<usize>().unwrap_or(1),
            _ => thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 4)),
        };
        Self::new(threads)
    }

    #[cfg(test)]
    pub fn threads(&self) -> usize {
        self.threads
    }

    pub fn pack_borrowed(&self, items: &[(&ChunkMesh, bool)]) -> Vec<PackedChunk> {
        let total: usize = items
            .iter()
            .map(|(m, _)| m.opaque.vertices.len() + m.translucent.vertices.len())
            .sum();
        if self.threads <= 1 || total < BORROWED_PARALLEL_MIN_VERTS || items.is_empty() {
            return items.iter().map(|&(m, n)| pack_chunk(m, n)).collect();
        }
        if items.len() == 1 {
            return vec![pack_chunk_parallel(items[0].0, items[0].1, self.threads)];
        }
        let next = AtomicUsize::new(0);
        let slots: Vec<_> = (0..items.len()).map(|_| Mutex::new(None)).collect();
        thread::scope(|s| {
            for _ in 0..self.threads.min(items.len()) {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(m, n)) = items.get(i) else {
                        break;
                    };
                    *slots[i].lock().unwrap() = Some(pack_chunk(m, n));
                });
            }
        });
        slots
            .into_iter()
            .map(|slot| slot.into_inner().unwrap().unwrap())
            .collect()
    }

    pub fn pack_owned(&mut self, items: Vec<(ChunkMesh, bool)>) -> Vec<(ChunkMesh, PackedChunk)> {
        let total: usize = items
            .iter()
            .map(|(m, _)| m.opaque.vertices.len() + m.translucent.vertices.len())
            .sum();
        if self.threads <= 1 || total < OWNED_PARALLEL_MIN_VERTS || items.is_empty() {
            return items
                .into_iter()
                .map(|(m, n)| {
                    let p = pack_chunk(&m, n);
                    (m, p)
                })
                .collect();
        }
        if items.len() == 1 {
            let (m, n) = items.into_iter().next().unwrap();
            let p = pack_chunk_parallel(&m, n, self.threads);
            return vec![(m, p)];
        }
        let count = items.len();
        let job = Arc::new(OwnedJob {
            items: items.into_iter().map(|v| Mutex::new(Some(v))).collect(),
            results: (0..count).map(|_| Mutex::new(None)).collect(),
            next: AtomicUsize::new(0),
            remaining: AtomicUsize::new(count),
            done_mu: Mutex::new(()),
            done_cv: Condvar::new(),
        });
        let pool = self
            .pool
            .get_or_insert_with(|| WorkerPool::spawn(self.threads - 1));
        if self.threads.min(count) > 1 {
            pool.dispatch(Arc::clone(&job));
        } else {
            job.work();
        }
        job.results
            .iter()
            .map(|slot| slot.lock().unwrap().take().unwrap())
            .collect()
    }
}
