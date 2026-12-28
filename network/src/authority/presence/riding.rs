//! 坐在船、矿车或坐骑上的人走一步，载具跟着走一步。
use super::motion::{path_clear_with_height, TerrainView};
use super::AuthorityState;
use crate::authority::exec_vehicle;
use crate::authority::wildlife::Footing;
use crate::authority::{TerrainSnapshot, TERRAIN_ID};
use mw_session::PlayerId;
use mw_transport::{BOAT_SEAT_UP, CART_SEAT_UP, MOUNT_SEAT_UP};
use mw_world::BlockPos;

impl AuthorityState {
    /// 乘载具的人走了一步，载具跟着走。
    pub(super) fn drag_vehicle(&mut self, id: PlayerId, feet: [f64; 3]) {
        let Some(ride_id) = self.wildlife.ride_of(id.0) else {
            return;
        };
        if let (Some(aboard), Some((space, _, _))) =
            (self.aboard(id), self.wildlife.carried_aboard(ride_id))
        {
            if space.0 == aboard.space {
                // 坐在驾驶位上时不要把甲板上的船或坐骑拽到驾驶座。
                if self.decks.seated(id, aboard.space, aboard.feet) {
                    return;
                }
                let local_feet = aboard.feet.map(f64::from);
                let free = self
                    .decks
                    .at(aboard.space, self.world.now_ms())
                    .is_some_and(|deck| {
                        let seat = self
                            .wildlife
                            .vehicle(ride_id)
                            .map_or(BOAT_SEAT_UP, |(k, _)| match k.as_str() {
                                mw_transport::CART_KIND => CART_SEAT_UP,
                                mw_transport::MOUNT_KIND => MOUNT_SEAT_UP,
                                _ => BOAT_SEAT_UP,
                            });
                        let low = [
                            local_feet[0],
                            local_feet[1] - f64::from(seat) + 0.05,
                            local_feet[2],
                        ];
                        path_clear_with_height(
                            &mut |p| Some(super::way::boxes(self, &deck, p)),
                            low,
                            low,
                            0.9,
                        )
                    });
                self.wildlife
                    .follow_deck_rider(id.0, space, local_feet, free);
                return;
            }
        }
        let Some((_, terrain)) = self.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
            return;
        };
        let view = TerrainView(&terrain.chunks);
        // 位置要写回 `wildlife`，先把三种载具各自的落脚处看好。
        let look = |seat: f64| {
            let at = [feet[0], feet[1] - seat, feet[2]];
            let low = [at[0], at[1] + 0.05, at[2]];
            let mut blocks = |p: BlockPos| {
                terrain.chunks.get(&p.chunk())?;
                Some(self.catalog.block_table.walk_boxes(&view, p))
            };
            Footing {
                water: exec_vehicle::afloat(self, at),
                rail: exec_vehicle::on_rail(self, at),
                free: path_clear_with_height(&mut blocks, low, low, 0.9),
            }
        };
        let footing =
            [BOAT_SEAT_UP, CART_SEAT_UP, MOUNT_SEAT_UP].map(|seat| (seat, look(f64::from(seat))));
        self.wildlife.follow_rider(id.0, feet, |seat| {
            let same = footing.iter().find(|(s, _)| *s == seat);
            same.map_or_else(Footing::default, |(_, f)| *f)
        });
    }
}
