//! 向服务端要窗口内容，以及直接布景。窗口的回话由 `receive` 收下。
use super::Headless;
use mw_network::authority::Scene;
use mw_world::Coord;

impl Headless {
    /// 直接在服务端世界里布景：摆方块、看方块、走拍，不看距离、权限和背包。
    pub fn stage<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Scene<'_>) -> R + Send + 'static,
    ) -> Result<R, String> {
        let done = self.auth.stage(move |scene| Ok(work(scene)));
        done.map_err(|e| format!("{e:#}"))
    }

    /// 向服务端要一次机器内容。
    pub fn query_machine(&mut self, pos: [Coord; 3]) {
        self.machine = None;
        self.replaced.retain(|(p, _)| *p != pos);
        self.machine_failed.remove(&pos);
        self.session.query_machine(pos);
    }

    /// 向服务端要一次容器内容。
    pub fn query_chest(&mut self, pos: [Coord; 3]) {
        self.chest = None;
        self.chest_wait += 1;
        self.session.query_chest(pos);
    }

    /// 取走服务端记下的洒出液体（拆掉有液体的储罐或断掉的流体管退不回去的部分）。
    pub fn take_spilled_fluids(&self) -> Result<Vec<mw_network::authority::SpilledFluid>, String> {
        self.auth
            .take_spilled_fluids()
            .map_err(|e| format!("{e:#}"))
    }
}
