//! 窗口绘制仍由调用线程录制，实验路径把提交和呈现交给一条常驻线程。

#[cfg(any(target_os = "windows", target_os = "linux"))]
use crate::DrawTimes;
use crate::{Frame, Renderer};
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
#[cfg(any(target_os = "windows", target_os = "linux"))]
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    sync::Arc,
    thread::{self, JoinHandle},
    time::Instant,
};

/// 窗口拥有的渲染器。Windows 和 Linux 可用 `MW_RENDER_THREAD=1` 启用实验提交线程。
///
/// 可写访问会等当前帧交回，防止队列写入越过尚未提交的命令。窗口事件循环应先
/// 调用 [Self::poll_frame]，繁忙时继续分派输入，收到完成通知后再修改图形资源。
pub struct WindowRenderer {
    renderer: Renderer,
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    worker: Option<Worker>,
}

impl WindowRenderer {
    /// 包装窗口渲染器并按启动设置选择提交路径。
    pub fn new(renderer: Renderer) -> Self {
        Self {
            renderer,
            #[cfg(any(target_os = "windows", target_os = "linux"))]
            worker: Worker::open(),
        }
    }

    /// 安装完成通知。回调在提交线程上调用，应尽快返回。
    pub fn set_waker(&mut self, wake: impl Fn() + Send + Sync + 'static) {
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        if let Some(worker) = &mut self.worker {
            worker.wake = Some(Arc::new(wake));
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        let _ = wake;
    }

    /// 接收上一帧结果。若返回 `false`，应先处理窗口事件，等通知后再准备绘制或修改渲染器。
    pub fn poll_frame(&mut self) -> Result<bool, String> {
        self.finish_frame(false)
    }

    /// 绘制一帧。应在 `poll_frame` 返回 `true` 后准备并交入场景和界面输出。
    pub fn draw_window(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        out: egui::FullOutput,
        file: Option<&Path>,
    ) -> Result<(), String> {
        if !self.poll_frame()? {
            return Err("上一帧还在提交，窗口不能开始绘制下一帧".into());
        }
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        if let (Some(worker), None, true) =
            (&mut self.worker, file, self.renderer.generation.is_none())
        {
            return self.renderer.draw_inner(
                frame,
                ctx,
                out,
                file,
                Some(&mut |frame| worker.send(frame)),
            );
        }
        self.renderer.draw(frame, ctx, out, file)
    }

    /// 收取截图结果。在窗口可绘制时、交入下一帧之前调用。
    pub fn poll_shots(&mut self) -> Vec<(PathBuf, Result<(), String>)> {
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        if self.worker.as_ref().is_some_and(|worker| worker.pending) {
            return Vec::new();
        }
        self.renderer.take_shots()
    }

    fn finish_frame(&mut self, wait: bool) -> Result<bool, String> {
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        if let Some(worker) = &mut self.worker {
            if let Some(done) = worker.receive(wait)? {
                let screen = &mut self.renderer.screen;
                screen.backlog.submitted(done.index);
                if let Some(timer) = &mut screen.timer {
                    timer.collect(&screen.device, &screen.queue);
                }
                self.renderer.times = done.times;
                self.renderer.free_egui_textures(done.free);
            }
            return Ok(!worker.pending);
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        let _ = wait;
        Ok(true)
    }
}

impl Deref for WindowRenderer {
    type Target = Renderer;

    fn deref(&self) -> &Renderer {
        &self.renderer
    }
}

impl DerefMut for WindowRenderer {
    fn deref_mut(&mut self) -> &mut Renderer {
        // 所有下一帧的队列写入，以及窗口重新配置，都等上一帧交还窗口贴图后才进行。
        // 失败原因由后续 poll_frame 报告。
        let _ = self.finish_frame(true);
        &mut self.renderer
    }
}

impl Drop for WindowRenderer {
    fn drop(&mut self) {
        let _ = self.finish_frame(true);
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        drop(self.worker.take());
    }
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
pub(crate) struct WindowFrame {
    pub queue: wgpu::Queue,
    pub commands: Vec<wgpu::CommandBuffer>,
    pub surface: wgpu::SurfaceTexture,
    pub times: DrawTimes,
    pub free: Vec<egui::TextureId>,
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
struct Completed {
    index: wgpu::SubmissionIndex,
    times: DrawTimes,
    free: Vec<egui::TextureId>,
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
impl WindowFrame {
    fn submit(self) -> Completed {
        let mut times = self.times;
        let start = Instant::now();
        let index = self.queue.submit(self.commands);
        let submitted = Instant::now();
        self.surface.present();
        let presented = Instant::now();
        mw_trace::past("thread.submit", start, submitted);
        mw_trace::past("thread.present", submitted, presented);
        times.submit += (submitted - start).as_secs_f32() * 1000.;
        times.present = (presented - submitted).as_secs_f32() * 1000.;
        Completed {
            index,
            times,
            free: self.free,
        }
    }
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
struct Job {
    frame: WindowFrame,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
struct Worker {
    jobs: Option<SyncSender<Job>>,
    finished: Receiver<Result<Completed, String>>,
    thread: Option<JoinHandle<()>>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    pending: bool,
    error: Option<String>,
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
impl Worker {
    fn open() -> Option<Self> {
        if std::env::var("MW_RENDER_THREAD").as_deref() != Ok("1") {
            return None;
        }
        let (jobs, incoming) = mpsc::sync_channel::<Job>(1);
        let (outgoing, finished) = mpsc::sync_channel(1);
        let thread = match thread::Builder::new()
            .name("mw-render-submit".into())
            .spawn(move || {
                while let Ok(Job { frame, wake }) = incoming.recv() {
                    let done = catch_unwind(AssertUnwindSafe(|| frame.submit())).map_err(|error| {
                        let reason = error
                            .downcast_ref::<String>()
                            .map(String::as_str)
                            .or_else(|| error.downcast_ref::<&str>().copied())
                            .unwrap_or("未知错误");
                        format!("渲染线程提交或呈现失败：{reason}")
                    });
                    let failed = done.is_err();
                    if outgoing.try_send(done).is_err() {
                        break;
                    }
                    if let Some(wake) = wake {
                        wake();
                    }
                    if failed {
                        break;
                    }
                }
            }) {
            Ok(thread) => thread,
            Err(error) => {
                eprintln!("无法启动渲染线程，继续使用同步提交：{error}");
                return None;
            }
        };
        eprintln!("已启用实验窗口渲染线程");
        Some(Self {
            jobs: Some(jobs),
            finished,
            thread: Some(thread),
            wake: None,
            pending: false,
            error: None,
        })
    }

    fn send(&mut self, frame: WindowFrame) -> Result<(), String> {
        // 只在窗口线程接收了上一帧结果后交进来，所以槽位此时为空。
        let job = Job {
            frame,
            wake: self.wake.clone(),
        };
        if self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.try_send(job).is_ok())
        {
            self.pending = true;
            return Ok(());
        }
        let error = "渲染线程无法接收窗口帧".to_string();
        self.error = Some(error.clone());
        Err(error)
    }

    fn receive(&mut self, wait: bool) -> Result<Option<Completed>, String> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        if !self.pending {
            return Ok(None);
        }
        let received = if wait {
            self.finished.recv().ok()
        } else {
            match self.finished.try_recv() {
                Ok(done) => Some(done),
                Err(TryRecvError::Empty) => return Ok(None),
                Err(TryRecvError::Disconnected) => None,
            }
        };
        self.pending = false;
        match received.unwrap_or_else(|| Err("渲染线程在交还窗口帧前已退出".into())) {
            Ok(done) => Ok(Some(done)),
            Err(error) => {
                self.error = Some(error.clone());
                Err(error)
            }
        }
    }
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
impl Drop for Worker {
    fn drop(&mut self) {
        drop(self.jobs.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(all(test, any(target_os = "windows", target_os = "linux")))]
mod tests;
