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
        let waves = med.waves.at(med.time_ms);
        if self.bodies[c.body].is_sleeping() {
            if ctl.idle()
                && !c.ballast.active(&ctl)
                && c.ballast.hatches.is_empty()
                && !(waves.is_some() && c.hydro_status.displacement > 0.0)
            {
                return;
            }
            self.bodies[c.body].wake_up(true);
        }
        let mut water =
            hydro_geom::water_footprint(c.bounds, &self.bodies[c.body], ground, grav_vec, c.reach);
        if water.near && water.normal.y > 0.99999 {
            water.waves = waves;
        }
        let mut f = Frame::new(&self.bodies[c.body], water);
        let rho_w = med.water_density as f32;
        // 装甲断缝可在未编辑格子的情况下合并隔舱。
        if c.holds.len() != c.ballast.hold_count {
            c.ballast.refresh_hatches(&c.grid, &c.holds);
        }
        let (deltas, fm) = flood::step_holds(
            &mut c.holds,
            &c.ballast.hatches,
            &mut f,
            dt,
            tune.gravity,
            rho_w,
        );
        if !c.ballast.tanks.is_empty() {
            c.ballast.step(
                &f,
                &ctl,
                crate::drive::ballast::Load {
                    rho: rho_w,
                    gravity: tune.gravity,
                    dt,
                    displacement: c.hydro_status.displacement,
                    fixed_mass: c.grid.mass().map_or(0.0, |m| m.mass) + fm,
                },
            );
        }
        if c.apply_flood_mass(deltas, fm, &mut self.bodies[c.body], &self.colliders) {
            f.sync_mass(&self.bodies[c.body]);
        }
        let (w, full) = (c.mass * tune.gravity, c.full_lift(&med, &tune));
        c.heat = c.works.step_heat(c.heat, &f, w, full, &ctl, dt);
        c.hydro_status =
            hydro::apply_buoyancy(&mut f, &c.hydro_cells, &c.holds, c.heat, &med, grav_vec, fm);
        for h in &c.ballast.hatches {
            c.hydro_status.freeboard = c
                .hydro_status
                .freeboard
                .min(-f.water().depth(f.out(h.port)));
        }
        let faces = c.faces.for_step(&f, &mut c.wave_faces);
        hydro::apply_water_drag(&mut f, faces, rho_w, dt, &tune);
        aero_drag::apply(&mut f, faces, med.air_density as f32, Vector::ZERO, dt);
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
