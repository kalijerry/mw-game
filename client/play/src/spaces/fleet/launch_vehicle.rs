//! 从 `fleet` 拆出：`launch_vehicle`、`at_wheel`、`drive_vehicle` 等。

use super::*;

impl VoxelGame {
    /// 把和 `core` 相连的方块变成载具，车头朝放核心时看的方向，并坐上去。
    pub fn launch_vehicle(&mut self, core: BlockPos) -> Result<SpaceKey, String> {
        if self.remote_life.is_some() {
            return Err(crate::i18n::tr("play.vehicle.offline"));
        }
        self.settle_works();
        let registry = self.registry.clone();
        let guards = self.dim.simulation.state().base.chests.guards.clone();
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return Err(crate::i18n::tr("play.vehicle.offline"));
        };
        let block = self.dim.streamer.world().block_or_air(core);
        let heading = yard.catalog.ahead(block);
        let factory = works::boarding(&self.dim.simulation, &*registry);
        // 其余能右键打开的方块也跟着走，只是在车上先停工。
        let idle = RefCell::new(Vec::new());
        let holds = |p: BlockPos, b: BlockId| {
            let usable = registry.def(b).is_some_and(|d| d.usable);
            if usable && !yard.catalog.is_core(b) && !yard.cargo.takes(b) && !factory.takes(p, b) {
                idle.borrow_mut().push((p, b));
            }
            false
        };
        guards.carrying(true);
        let lifted = yard
            .fleet
            .launch(
                self.dim.streamer.world_mut(),
                &mut self.dim.spaces.spaces,
                &yard.catalog,
                (core, heading),
                &holds,
            )
            .map_err(|e| e.to_string());
        guards.carrying(false);
        let (key, moved) = lifted?;
        let idle = idle.into_inner();
        self.move_cargo(&moved, 0, &idle);
        self.note_idle(&idle);
        self.touch_works(key);
        self.drive_vehicle(key);
        Ok(key)
    }

    /// 世界里这一点是不是 `key` 这辆车的驾驶座。
    pub(crate) fn at_wheel(&self, key: u32, feet: DVec3) -> bool {
        let yard = self.dim.spaces.yard.as_ref();
        let seat = yard.and_then(|y| y.seat(SpaceKey(key)));
        seat.is_some_and(|(at, _)| at.distance(feet) < 0.6)
    }

    /// 坐上一辆载具的驾驶位。
    pub fn drive_vehicle(&mut self, key: SpaceKey) -> bool {
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return false;
        };
        let Some((feet, yaw)) = yard.seat(key) else {
            return false;
        };
        yard.driving = Some(key);
        yard.sneak_down = true;
        yard.yaw = yaw;
        self.dim.spaces.step_out();
        self.player.set_seat(Some((feet, SEAT_EYE)));
        true
    }

    /// 离开驾驶位，站到核心旁边的甲板上；没有落脚处就站在核心上面。
    pub fn leave_vehicle(&mut self) {
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return;
        };
        let Some(key) = yard.driving.take() else {
            return;
        };
        self.player.set_seat(None);
        yard.fleet.control(key, Controls::default());
        self.tell_left(key);
        let Some(yard) = self.dim.spaces.yard.as_ref() else {
            return;
        };
        let (Some(core), Some(pose)) = (yard.fleet.core(key), yard.fleet.shown(key)) else {
            return;
        };
        let feet = self.dim.spaces.spaces.get(key).and_then(|space| {
            let open = |p: BlockPos| !self.registry.is_solid(space.get(p));
            let spots = [[1, 0], [-1, 0], [0, 1], [0, -1]]
                .into_iter()
                .flat_map(|[x, z]| [0, 1].map(|y| core.offset([x, y, z])));
            spots
                .into_iter()
                .find(|p| open(*p) && open(p.offset([0, 1, 0])) && !open(p.offset([0, -1, 0])))
        });
        let (cell, up) = feet.map_or((core, 1.02), |p| (p, 0.02));
        self.stand_aboard(key, pose, cell, up);
    }
}
