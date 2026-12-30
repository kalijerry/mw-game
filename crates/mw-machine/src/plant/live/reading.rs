//! 从最近一次在线分配读取在制批次的当前授权，不重新排产。

use super::Plant;

impl Plant {
    /// 在线排产中该设备当前获准运行的批次数。没有当前授权快照时返回 `None`。
    pub fn scheduled_running_batches(&self, id: usize) -> Option<usize> {
        if !self.machines.contains_key(&id) {
            return None;
        }
        let machine = self.machine(id);
        if machine.is_blocked() || machine.batches.is_empty() {
            return Some(0);
        }
        let schedule = &self.live;
        schedule.selector.as_ref()?;
        if !schedule.current(self) {
            return None;
        }
        schedule.page_of(id)?.running_batches(id, &machine)
    }
}
