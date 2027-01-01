//! 从 `rider` 拆出：`switch`、`unwind`、`shove`。

use super::*;

impl Rider {
    pub(super) fn switch<R: BlockRegistry>(
        &mut self,
        player: &mut Player,
        to: Option<&Nearby<'_>>,
        feet: Option<[f64; 3]>,
        outside: &dyn VoxelView,
        registry: &R,
        must: bool,
    ) -> bool {
        let placed = to.map_or(OUTSIDE, |n| n.placed);
        let (mut carried, view) = between(player, &self.here, &placed, self.settle.turn());
        if let Some(feet) = feet {
            let moved = p3(feet) - carried.pos;
            carried.pos += moved;
            carried.previous += moved;
        }
        let inside = to.map(|n| n.view(registry));
        let around: &dyn VoxelView = match &inside {
            Some(v) => v,
            None => outside,
        };
        let mut body = player.body.clone();
        body.pos = carried.pos;
        let mut lift = 0.0;
        while any_solid(around, &body.aabb(&player.cfg)) {
            lift += 0.05;
            if lift > LIFT {
                // 那边没有容身之处就先不换。原来的空间已经没了时只能照换，由宿主处理。
                if must {
                    break;
                }
                return false;
            }
            body.pos.y = carried.pos.y + f64::from(lift);
        }
        if lift <= LIFT {
            carried.pos.y += f64::from(lift);
            carried.previous.y += f64::from(lift);
        }
        player.carry(carried);
        self.current = to.map(|n| n.key);
        self.here = placed;
        self.settle = view.settle;
        self.substep_accum = 0.0;
        self.contact = HabitatContact {
            in_volume: to.is_some_and(|n| matches!(n.placed.grid, Grid::Ring(_))),
            ..HabitatContact::default()
        };
        if feet.is_none() && to.is_some_and(|n| matches!(n.placed.grid, Grid::Ring(_))) {
            // 进入居住舱体积绝不自动授予站立。
            player.body.on_ground = false;
            player.body.contact = None;
        }
        true
    }

    /// 绕过整圈以后把坐标收回来，免得越走越大、精度变差。
    pub(super) fn unwind(&self, player: &mut Player) {
        let at = player.body.pos.to_array();
        let home = self.here.grid.unwind(at);
        if home != at {
            let by = p3(home) - player.body.pos;
            player.carry(Carried {
                pos: player.body.pos + by,
                previous: player.previous() + by,
                vel: player.body.vel,
                look: player.look,
            });
        }
    }

    /// 在主世界里飞的这一帧，撞上别的空间就停住。
    pub(super) fn stop_at<R: BlockRegistry>(
        &self,
        player: &mut Player,
        nearby: &[Nearby<'_>],
        outside: &dyn VoxelView,
        registry: &R,
    ) {
        let Some(from) = self.last else {
            return;
        };
        let home = Home {
            view: outside,
            placed: OUTSIDE,
        };
        let views: Vec<_> = nearby
            .iter()
            .map(|n| (n.view(registry), n.placed))
            .collect();
        let others: Vec<Home<'_>> = views
            .iter()
            .map(|(view, placed)| Home {
                view,
                placed: *placed,
            })
            .collect();
        stop_at(player, &home, &others, glam::DVec3::from(from));
    }

    pub(super) fn shove<R: BlockRegistry>(
        &self,
        player: &mut Player,
        nearby: &[Nearby<'_>],
        outside: &dyn VoxelView,
        registry: &R,
    ) -> bool {
        let own = nearby.iter().find(|n| Some(n.key) == self.current);
        let own = own.map(|n| n.view(registry));
        let home = Home {
            view: own.as_ref().map_or(outside, |v| v),
            placed: self.here,
        };
        let mut crushed = false;
        for n in nearby.iter().filter(|n| Some(n.key) != self.current) {
            let view = n.view(registry);
            let other = Home {
                view: &view,
                placed: n.placed,
            };
            crushed |= push(player, &home, &other);
        }
        if self.current.is_some() {
            let world = Home {
                view: outside,
                placed: OUTSIDE,
            };
            crushed |= push(player, &home, &world);
        }
        crushed
    }
}
