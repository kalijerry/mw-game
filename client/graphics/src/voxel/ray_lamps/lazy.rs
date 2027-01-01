//! 第一次有值得做硬件粗筛的受光面时，在后台编译管线。
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, OnceLock};

use super::{Layout, Output, ShaderPack};
use wgpu::{BindGroupLayout, Device, RenderPipeline};

#[derive(Clone)]
pub(in crate::voxel) struct Recipe(Arc<Shared>);

struct Shared {
    groups: [BindGroupLayout; 4],
    cached: bool,
    layout: OnceLock<Result<Layout, String>>,
}

impl Recipe {
    pub(in crate::voxel) fn new(device: &Device, groups: [&BindGroupLayout; 4]) -> Option<Self> {
        crate::ray_lamps::enabled(device).then(|| {
            Self(Arc::new(Shared {
                groups: groups.map(Clone::clone),
                cached: crate::ray_lamps::cube_mode(),
                layout: OnceLock::new(),
            }))
        })
    }

    fn build(&self, device: &Device, pack: &ShaderPack, output: Output) -> Result<Ready, String> {
        let shared = &self.0;
        let layout = shared
            .layout
            .get_or_init(|| Layout::new(device, shared.groups.each_ref(), shared.cached))
            .as_ref()
            .map_err(Clone::clone)?;
        let pipeline = crate::guarded(device, || layout.pipeline(device, pack, output))??;
        Ok(Ready {
            layout: layout.clone(),
            pipeline,
        })
    }
}

pub(in crate::voxel) struct Ready {
    pub(in crate::voxel) layout: Layout,
    pub(in crate::voxel) pipeline: RenderPipeline,
}

enum State {
    Idle,
    Building(Receiver<Result<Ready, String>>),
    Ready(Arc<Ready>),
    Failed,
}

pub(in crate::voxel) struct Lazy {
    recipe: Recipe,
    pack: Arc<ShaderPack>,
    output: Output,
    state: Mutex<State>,
}

impl Lazy {
    pub(in crate::voxel) fn new(recipe: Recipe, pack: ShaderPack, output: Output) -> Self {
        Self {
            recipe,
            pack: Arc::new(pack),
            output,
            state: Mutex::new(State::Idle),
        }
    }

    pub(in crate::voxel) fn cached(&self) -> bool {
        self.recipe.0.cached
    }

    pub(in crate::voxel) fn get_or_start(&self, device: &Device) -> Option<Arc<Ready>> {
        let mut state = self.state.lock().unwrap();
        match &*state {
            State::Ready(ready) => Some(ready.clone()),
            State::Failed => None,
            State::Building(result) => {
                let result = match result.try_recv() {
                    Ok(result) => result,
                    Err(TryRecvError::Empty) => return None,
                    Err(TryRecvError::Disconnected) => Err("编译线程意外退出".into()),
                };
                match result {
                    Ok(ready) => {
                        let ready = Arc::new(ready);
                        *state = State::Ready(ready.clone());
                        Some(ready)
                    }
                    Err(error) => {
                        eprintln!("硬件灯光查询管线不可用，沿用体素步进（{error}）");
                        *state = State::Failed;
                        None
                    }
                }
            }
            State::Idle => {
                let permit = CompilePermit::try_acquire()?;
                let recipe = self.recipe.clone();
                let pack = self.pack.clone();
                let output = self.output;
                let device = device.clone();
                let (send, receive) = mpsc::channel();
                let work = move || {
                    let _permit = permit;
                    eprintln!("开始编译硬件灯光查询管线");
                    let result = recipe.build(&device, &pack, output);
                    let _ = send.send(result);
                };
                match std::thread::Builder::new()
                    .name("lamp ray pipelines".into())
                    .spawn(work)
                {
                    Ok(_) => *state = State::Building(receive),
                    Err(error) => {
                        eprintln!("无法启动硬件灯光编译线程，沿用体素步进（{error}）");
                        *state = State::Failed;
                    }
                }
                None
            }
        }
    }
}

// 同一进程只允许一项在途。切换档位或输出时旧结果随原管线丢弃。
static COMPILING: AtomicBool = AtomicBool::new(false);

struct CompilePermit;

impl CompilePermit {
    fn try_acquire() -> Option<Self> {
        COMPILING
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
            .ok()
            .map(|_| Self)
    }
}

impl Drop for CompilePermit {
    fn drop(&mut self) {
        COMPILING.store(false, Ordering::Release);
    }
}
