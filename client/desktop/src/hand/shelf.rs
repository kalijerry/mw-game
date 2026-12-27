//! 手持模型要的整套材质包：在后台线程上读一份，第一人称的手和第三人称的轮廓共用。
//!
//! 材质包有上万张贴图，放在窗口线程上读会让进世界的第一帧卡住一两秒。最后一个用它的放手后就释放，
//! 下次进世界重新读，换过的材质包才会生效。

use super::assets::Assets;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

/// 读完才有值；里面是 `None` 表示材质包读不出来。
type Slot = OnceLock<Option<Assets>>;

static CURRENT: Mutex<Weak<Slot>> = Mutex::new(Weak::new());

/// 正在读或读好的那一份。
#[derive(Clone)]
pub(crate) struct Shelf(Arc<Slot>);

impl Shelf {
    /// 有人在用就共用那一份，没有就开始读。不等它读完。
    pub(crate) fn open() -> Self {
        let mut current = CURRENT.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(slot) = current.upgrade() {
            return Self(slot);
        }
        let slot = Arc::new(Slot::new());
        *current = Arc::downgrade(&slot);
        let shelf = Self(slot);
        let reader = shelf.clone();
        // 开不了线程就留到第一次等它的人来读，画面上没有手，别的不受影响。
        let _ = std::thread::Builder::new()
            .name("load-hand".into())
            .spawn(move || {
                reader.wait();
            });
        shelf
    }

    /// 没读完或读不出来时是 `None`。
    pub(crate) fn get(&self) -> Option<&Assets> {
        self.0.get()?.as_ref()
    }

    /// 等它读完。离屏截图用，窗口线程不要调。
    pub(crate) fn wait(&self) -> Option<&Assets> {
        let load = || {
            Assets::load()
                .map_err(|e| eprintln!("手持模型不可用：{e}"))
                .ok()
        };
        self.0.get_or_init(load).as_ref()
    }

    /// 读完了，不论成没成。
    pub(crate) fn done(&self) -> bool {
        self.0.get().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn users_share_one_copy_read_off_the_calling_thread() {
        let (hand, outline) = (Shelf::open(), Shelf::open());
        assert!(Arc::ptr_eq(&hand.0, &outline.0));
        let read = hand.wait().expect("仓库自带材质包") as *const Assets;
        assert!(outline.done());
        assert!(std::ptr::eq(read, outline.get().unwrap()));
    }
}
