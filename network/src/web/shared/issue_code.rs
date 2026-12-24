//! 从 `shared` 拆出：`issue_code`、`publish`、`explore` 等。

use super::*;

impl Drop for Shared {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub(super) fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub(super) fn read<T, E>(file: &Path, parse: impl FnOnce(&[u8]) -> Result<T, E>) -> Option<T> {
    let bytes = std::fs::read(file).ok()?;
    match parse(&bytes) {
        Ok(v) => Some(v),
        Err(_) => {
            eprintln!("网页控制台存档 {} 无法读取，从空白开始", file.display());
            None
        }
    }
}

pub(super) fn write(file: &Path, bytes: &[u8]) -> bool {
    let tmp = file.with_extension("tmp");
    match std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, file)) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("网页控制台存档失败 {}：{e}", file.display());
            false
        }
    }
}

impl Shared {
    /// 给玩家（账户编号等于玩家编号）发一个配对码，5 分钟内有效，只能用一次。
    pub fn issue_code(&self, player: u64) -> Result<String, String> {
        self.gateway
            .issue_code(player, wall_ms())
            .map_err(|e| format!("{e:?}"))
    }

    /// 发布一列区块的地表；有变化时让对应地图瓦片失效。
    pub(in super::super) fn publish<B: BlockSource + ?Sized>(
        &self,
        src: &B,
        cx: Coord,
        cz: Coord,
        near_y: i32,
    ) {
        if self.map.columns.publish(src, cx, cz, near_y) {
            self.service.invalidate_chunk(DIM, cx, cz);
            self.touch(true, false);
        }
    }

    /// 记下队伍到过的区块；新到过的区块让瓦片刷新，网页上迷雾随之散开。
    pub(in super::super) fn explore(&self, team: u64, cx: Coord, cz: Coord) {
        if self.map.fog.explore(team, cx, cz) {
            self.service.invalidate_chunk(DIM, cx, cz);
            self.touch(false, true);
        }
    }

    pub(super) fn touch(&self, columns: bool, fog: bool) {
        self.map.version.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut s) = self.state.lock() {
            s.columns_dirty |= columns;
            s.fog_dirty |= fog;
        }
    }

    /// 距上次存盘够久且有改动时存盘。
    pub(in super::super) fn save_if_due(&self) {
        let due = self
            .state
            .lock()
            .is_ok_and(|s| s.last.elapsed() >= SAVE_EVERY);
        if due {
            self.save();
        }
    }

    /// 先写临时文件再换名；写失败只打日志，下次再试。
    pub fn save(&self) {
        let Ok(mut s) = self.state.lock() else { return };
        s.last = Instant::now();
        if s.columns_dirty && write(&self.dir.join("columns.bin"), &self.map.columns.encode()) {
            s.columns_dirty = false;
        }
        if s.fog_dirty && write(&self.dir.join("fog.bin"), &self.map.fog.encode()) {
            s.fog_dirty = false;
        }
    }
}
