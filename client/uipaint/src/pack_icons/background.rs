//! 每套材质包的后台图标准备与界面上传。

use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, SyncSender};

use egui::ViewportId;

use super::*;

/// 包括排队、正在解码和已完成但还未领取的任务。
const MAX_IN_FLIGHT: usize = 32;

struct Request {
    item: ItemId,
    files: Arc<IconFiles>,
    viewport: ViewportId,
}

struct Completion {
    item: ItemId,
    prepared: Option<PreparedIcon>,
    problems: Vec<String>,
}

pub(super) struct Background {
    requests: SyncSender<Request>,
    results: Receiver<Completion>,
    pending: RefCell<HashSet<ItemId>>,
    stopped: Arc<AtomicBool>,
}

impl Background {
    fn start<F>(icons: &PackIcons, draw: Arc<F>) -> Self
    where
        F: Fn(&str) -> Option<IconPixels> + Send + Sync + 'static,
    {
        let (requests, input) = mpsc::sync_channel::<Request>(MAX_IN_FLIGHT);
        let (output, results) = mpsc::channel();
        let resolver = icons.resolver.clone();
        let ctx = icons.ctx.clone();
        let stopped = Arc::new(AtomicBool::new(false));
        let cancelled = stopped.clone();
        let worker = std::thread::Builder::new()
            .name("item-icons".into())
            .spawn(move || {
                for request in input {
                    if cancelled.load(Ordering::Acquire) {
                        break;
                    }
                    let problems = RefCell::default();
                    let prepared = resolver.lock().unwrap().prepare(
                        &request.files,
                        Some(draw.as_ref()),
                        &problems,
                    );
                    let completion = Completion {
                        item: request.item,
                        prepared,
                        problems: problems.into_inner(),
                    };
                    if cancelled.load(Ordering::Acquire) || output.send(completion).is_err() {
                        break;
                    }
                    ctx.request_repaint_of(request.viewport);
                }
            });
        if let Err(error) = worker {
            icons
                .problems
                .borrow_mut()
                .push(format!("无法启动图标准备线程：{error}"));
        }
        Self {
            requests,
            results,
            pending: RefCell::default(),
            stopped,
        }
    }

    fn request(&self, item: ItemId, files: &Arc<IconFiles>, viewport: ViewportId) {
        let mut pending = self.pending.borrow_mut();
        if pending.len() == MAX_IN_FLIGHT || pending.contains(&item) {
            return;
        }
        let request = Request {
            item,
            files: files.clone(),
            viewport,
        };
        if self.requests.try_send(request).is_ok() {
            pending.insert(item);
        }
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        // 断开请求通道唤醒空闲线程。线程自行退出，切换包无需等正在解码的图片。
        self.stopped.store(true, Ordering::Release);
    }
}

impl PackIcons {
    /// 配置线程安全的方块补图回调，在后台准备绘制所需像素。
    /// 配好包和错误贴图后，在第一次绘制前调用。等待期间使用平面图标。
    /// 显式查询 `resolve`、`has` 和 `origin` 仍然同步。
    pub fn with_background(
        mut self,
        draw: impl Fn(&str) -> Option<IconPixels> + Send + Sync + 'static,
    ) -> Self {
        let draw = Arc::new(draw);
        self.background = Some(Background::start(&self, draw.clone()));
        self.fill(move |key| draw(key));
        self
    }

    pub(super) fn collect_ready(&self) {
        let Some(background) = &self.background else {
            return;
        };
        let mut changed = false;
        for completion in background.results.try_iter() {
            self.accept(background, completion);
            changed = true;
        }
        if changed {
            // 缺图结果也释放队列空间，重绘时可以重试上一帧排不进去的图标。
            self.revision.set(next_revision());
        }
    }

    pub(super) fn wait_for_icon(&self, item: ItemId) {
        let Some(background) = &self.background else {
            return;
        };
        while background.pending.borrow().contains(&item) {
            let Ok(completion) = background.results.recv() else {
                break;
            };
            self.accept(background, completion);
            self.revision.set(next_revision());
        }
    }

    fn accept(&self, background: &Background, completion: Completion) {
        background.pending.borrow_mut().remove(&completion.item);
        self.problems.borrow_mut().extend(completion.problems);
        let slot = &self.slots[&completion.item];
        if slot.texture.get().is_none() {
            match completion.prepared {
                Some(prepared) => *slot.prepared.borrow_mut() = Some(prepared),
                None => {
                    let _ = slot.texture.set(None);
                }
            }
        }
    }

    fn paint_texture(&self, painter: &Painter, item: ItemId) -> Option<&TextureHandle> {
        let Some(background) = &self.background else {
            return self.texture(item);
        };
        self.collect_ready();
        let slot = self.slots.get(&item)?;
        if let Some(texture) = slot.texture.get() {
            return texture.as_ref();
        }
        if let Some(prepared) = slot.prepared.take() {
            return slot
                .texture
                .get_or_init(|| Some(self.upload(slot, prepared)))
                .as_ref();
        }
        background.request(item, &slot.files, painter.ctx().viewport_id());
        None
    }
}

impl IconSource for PackIcons {
    fn revision(&self) -> u64 {
        self.collect_ready();
        self.revision.get()
    }

    fn paint(&self, painter: &Painter, rect: Rect, item: ItemId, color: Color32) {
        match self.paint_texture(painter, item) {
            Some(t) => {
                let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                painter.image(t.id(), rect.shrink(1.0), uv, Color32::WHITE);
            }
            None => self.fallback.paint(painter, rect, item, color),
        }
    }
}
