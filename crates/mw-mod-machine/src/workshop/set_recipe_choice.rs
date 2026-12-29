//! 从 `workshop` 拆出：`set_recipe_choice`、`is_machine`、`is_valve_at` 等。

use super::*;

impl mw_power::PageExecutor for Pages<'_> {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        self.0.fixed_pages(data, size, f);
    }

    fn generate<T: Send, F: Fn(usize) -> T + Send + Sync>(
        &self,
        len: usize,
        size: usize,
        f: F,
    ) -> Vec<T> {
        self.0.generate(len, size, f)
    }

    fn join<A: Send, B: Send>(
        &self,
        left: impl FnOnce() -> A + Send,
        right: impl FnOnce() -> B + Send,
    ) -> (A, B) {
        self.0.pair(left, right)
    }
}

impl Workshop {
    /// 给该位置的机器指定配方，`None` 恢复按库存自动选。指定会取消当前订单，
    /// 已在做的批次不受影响。配方不属于这台机器的方块时拒绝。
    pub fn set_recipe_choice(
        &mut self,
        pos: BlockPos,
        choice: Option<u32>,
    ) -> Result<(), &'static str> {
        let id = self
            .factory
            .machines
            .machine_at(pos)
            .ok_or("该位置没有机器")?;
        let mut machine = self.factory.plant.machine_mut(id);
        if choice.is_some_and(|c| !self.choices.offers(&machine, c, self.research.open())) {
            return Err("这台机器做不了该配方");
        }
        machine.set_recipe_choice(choice);
        drop(machine);
        self.factory.plant.refresh_machine_port(id);
        Ok(())
    }

    /// 位置上是否存在可用机器。
    pub fn is_machine(&self, pos: BlockPos) -> bool {
        self.factory.machines.machine_at(pos).is_some()
    }

    /// 位置上是否为手动/信号控制的阀门。
    pub fn is_valve_at(&self, pos: BlockPos) -> bool {
        self.factory.is_valve_at(pos)
    }

    /// 受控阀门当前有效开启状态，不是受控阀门则返回 `None`。
    pub fn valve_open(&self, pos: BlockPos) -> Option<bool> {
        self.factory.valve_open(pos)
    }

    /// 设置受控阀门的手动开关状态，返回设置后的有效状态。
    pub fn set_valve_open(&mut self, pos: BlockPos, open: bool) -> Option<bool> {
        self.factory.set_valve_open(pos, open)
    }

    /// 翻转受控阀门的手动开关状态，返回翻转后的有效状态。
    pub fn toggle_valve(&mut self, pos: BlockPos) -> Option<bool> {
        self.factory.toggle_valve(pos)
    }
}
