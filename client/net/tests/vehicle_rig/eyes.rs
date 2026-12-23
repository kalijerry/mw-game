//! 客户端手里拿什么、往哪看、看到的车是什么样。
use super::Client;
use glam::{Quat, Vec3};
use mw_items::{ItemStack, PlayerInv};
use mw_play::default_items;
use mw_world::BlockPos;

impl Client {
    /// 手里拿上一件 `item`，和服务端背包里的一样。
    #[allow(dead_code)]
    pub fn hold(&mut self, item: &str) {
        let (items, _) = default_items().unwrap();
        let stack = ItemStack::new(items.id(item).unwrap(), 1);
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        inv.inv.set(0, Some(stack));
        self.bag = Some((inv, items));
    }

    pub fn look_at(&mut self, at: Vec3) {
        let to = (at.as_dvec3() - self.game.player().camera().eye).as_vec3();
        let look = &mut self.game.player_mut().look;
        look.yaw = to.x.atan2(-to.z);
        look.pitch = to.y.atan2(to.x.hypot(to.z));
    }

    /// 这个客户端看到的载具上有几格方块。
    #[allow(dead_code)]
    pub fn cells(&self) -> usize {
        let Some(&key) = self.game.vehicles().first() else {
            return 0;
        };
        let around = (-6..=6).flat_map(|x| (-6..=6).map(move |z| (x, z)));
        around
            .flat_map(|(x, z)| (-4..=4).map(move |y| BlockPos::new(x, y, z)))
            .filter(|p| self.game.space_block(key, *p).is_some_and(|b| b.0 != 0))
            .count()
    }

    /// 这个客户端看到的载具，和它画在哪。
    pub fn car(&self) -> Option<(Vec3, Quat)> {
        let pose = self.game.vehicle_pose(*self.game.vehicles().first()?)?;
        let at = Vec3::from(pose.at.map(|v| v as f32));
        Some((at, Quat::from_array(pose.turn.0.map(|v| v as f32))))
    }
}
