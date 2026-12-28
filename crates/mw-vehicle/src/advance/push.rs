//! 从 `advance` 拆出：`push`、`crash`。

use super::*;

impl World {
    pub(super) fn push(
        &mut self,
        id: CraftId,
        ground: &dyn Ground,
        temp_bp: Option<&rp::DefaultBroadPhase>,
    ) {
        let dt = self.dt;
        let Some(at) = self.crafts.get(&id).map(|c| {
            let p = self.bodies[c.body].center_of_mass();
            [f64::from(p.x), f64::from(p.y), f64::from(p.z)]
        }) else {
            return;
        };
        let (tune, med) = (
            self.effective_tune(at),
            self.medium_sample(at, self.time_ms),
        );
        let g = self.gravity_sample(at, self.time_ms).accel;
        let grav_vec = Vector::new(g[0] as f32, g[1] as f32, g[2] as f32);
        let c = self.crafts.get_mut(&id).expect("checked");
        let ctl = c.controls;
        if self.bodies[c.body].is_sleeping() {
            if ctl.idle() {
                return;
            }
            self.bodies[c.body].wake_up(true);
        }
        let water = hydro_geom::water_footprint(
            c.grid.bounds(),
            &self.bodies[c.body],
            ground,
            grav_vec,
            c.reach,
        );
        let mut f = Frame::new(&self.bodies[c.body], water);
        let (mut holds, rho_w) = (std::mem::take(&mut c.holds), med.water_density as f32);
        let (deltas, fm) = flood::step_holds(&mut holds, &mut f, dt, tune.gravity, rho_w);
        c.holds = holds;
        if c.apply_flood_mass(deltas, fm, &mut self.bodies[c.body], &self.colliders) {
            f.sync_mass(&self.bodies[c.body]);
        }
        let (w, full) = (c.mass * tune.gravity, c.full_lift(&med, &tune));
        c.heat = c.works.step_heat(c.heat, &f, w, full, &ctl, dt);
        c.hydro_status =
            hydro::apply_buoyancy(&mut f, &c.hydro_cells, &c.holds, c.heat, &med, grav_vec, fm);
        hydro::apply_water_drag(&mut f, &c.faces, rho_w, dt, &tune);
        aero_drag::apply(&mut f, &c.faces, med.air_density as f32, Vector::ZERO, dt);
        c.works.apply(
            &mut f,
            (&ctl, c.current),
            (c.mass, dt),
            &med,
            &tune,
            c.armor.as_ref(),
        );
        if !c.wheels.is_empty() {
            let filter = rp::QueryFilter::default().exclude_rigid_body(c.body);
            let dispatch = self.narrow.query_dispatcher();
            let query = |b: &'_ rp::DefaultBroadPhase, ray: &rp::Ray, far| {
                b.as_query_pipeline(dispatch, &self.bodies, &self.colliders, filter)
                    .cast_ray_and_get_normal(ray, far, true)
            };
            let bodies = &self.bodies;
            let colliders = &self.colliders;
            let push = c.works.wheel_push(c.current, &tune);
            c.presses = wheel::apply(
                &mut c.wheels,
                &mut f,
                &ctl,
                (c.mass, push, dt),
                &tune,
                |ray, far| {
                    let hits = [Some(&self.broad), temp_bp].map(|b| query(b?, &ray, far));
                    let near = |a: &(_, rp::RayIntersection), b: &(_, rp::RayIntersection)| {
                        a.1.time_of_impact.total_cmp(&b.1.time_of_impact)
                    };
                    let (h, hit) = hits.into_iter().flatten().min_by(near)?;
                    let body = colliders
                        .get(h)
                        .and_then(|c| c.parent())
                        .and_then(|b| bodies.get(b).map(|rb| (b, rb)));
                    let at = ray.origin + ray.dir * hit.time_of_impact;
                    Some(Touch {
                        far: hit.time_of_impact,
                        normal: hit.normal,
                        velocity: body.map_or(Vector::ZERO, |(_, rb)| rb.velocity_at_point(at)),
                        body: body.map(|(b, rb)| (b, rb.mass())),
                    })
                },
            );
        }
        c.last_ledger = f.ledger;
        let b = &mut self.bodies[c.body];
        b.reset_forces(false);
        b.reset_torques(false);
        b.add_force(f.force, false);
        b.add_torque(f.torque, false);
    }

    /// 撞碎的格子拿掉。碎掉的部分吸收一部分冲击，剩下的还给双方，看起来是撞穿而不是弹开。
    pub(super) fn crash(&mut self, ground: &dyn Ground) -> Vec<Event> {
        let tune = self.effective_tune([0.0; 3]);
        let hit = damage::find(&damage::Scene {
            narrow: &self.narrow,
            colliders: &self.colliders,
            crafts: &self.crafts,
            owners: &self.owners,
            ground,
            tune: &tune,
            dt: self.dt,
            strain: &self.strain,
        });
        self.strain = hit.strain;
        let mut events: Vec<Event> = Vec::new();
        let mut hurt: Vec<CraftId> = Vec::new();
        for &(id, cell) in &hit.craft {
            let Some(c) = self.crafts.get_mut(&id) else {
                continue;
            };
            let Some(was) = c.grid.remove(cell) else {
                continue;
            };
            let b = &self.bodies[c.body];
            let at = b.translation() + *b.rotation() * skin::point(crate::grid::mid(cell));
            events.push(Event::CellBroken {
                craft: id,
                cell,
                was,
                at: at.into(),
            });
            if !hurt.contains(&id) {
                hurt.push(id);
            }
        }
        for r in &hit.refund {
            for (who, push) in [(r.to, r.push), (r.from, -r.push)] {
                if let Some(c) = who.and_then(|id| self.crafts.get(&id)) {
                    self.bodies[c.body].apply_impulse_at_point(push, r.at, true);
                }
            }
        }
        for id in hurt {
            self.settle(id, false, &mut events);
        }
        events.extend(hit.ground.iter().map(|&c| Event::GroundBroken(c)));
        events
    }
}
