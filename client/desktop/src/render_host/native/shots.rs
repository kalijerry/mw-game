//! 显式请求才读回。呈现线程按回执领取，PNG 在独立工作线程编码。
use super::abi::{Device, Reply};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    thread::JoinHandle,
};

type Saved = (PathBuf, Result<(), String>);
#[derive(Default)]
pub(super) struct Shots {
    next: u64,
    waiting: BTreeMap<u64, (PathBuf, [u32; 2])>,
    saving: Vec<(PathBuf, JoinHandle<Result<(), String>>)>,
    done: Vec<Saved>,
}

impl Shots {
    pub fn request(&mut self, path: &Path, size: [u32; 2]) -> u64 {
        self.next += 1;
        self.waiting.insert(self.next, (path.into(), size));
        self.next
    }
    pub fn collect(&mut self, gpu: &mut Device, reply: &Reply) -> Result<(), String> {
        if reply.capture != 0 {
            let (path, [w, h]) = self
                .waiting
                .remove(&reply.capture)
                .ok_or("找不到对应的截图请求")?;
            let mut rgba = vec![0; w as usize * h as usize * 4];
            gpu.pixels(reply.capture, &mut rgba)?;
            let output = path.clone();
            match std::thread::Builder::new()
                .name("native-png".into())
                .spawn(move || mw_graphics::write_png(&output, w, h, &rgba))
            {
                Ok(worker) => self.saving.push((path, worker)),
                Err(e) => self.done.push((path, Err(e.to_string()))),
            }
        }
        Ok(())
    }
    pub fn missed(&mut self, id: u64) {
        if let Some((path, _)) = self.waiting.remove(&id) {
            self.done
                .push((path, Err("呈现表面已变更，本帧未截图".into())));
        }
    }
    pub fn cancel(&mut self, reason: &str) {
        for (_, (path, _)) in std::mem::take(&mut self.waiting) {
            self.done.push((path, Err(reason.into())));
        }
    }
    pub fn take(&mut self) -> Vec<Saved> {
        for i in (0..self.saving.len()).rev() {
            if self.saving[i].1.is_finished() {
                let (path, worker) = self.saving.swap_remove(i);
                self.done.push((
                    path,
                    worker.join().unwrap_or_else(|_| Err("截图编码失败".into())),
                ));
            }
        }
        std::mem::take(&mut self.done)
    }
}
