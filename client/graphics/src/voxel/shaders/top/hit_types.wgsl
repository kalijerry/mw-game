const HIT_NO_SLOT = 0xffffffffu;
struct HitPlan { read_slot: u32, write_slot: u32, previous_layer: f32 }
const NO_HIT_PLAN = HitPlan(HIT_NO_SLOT, HIT_NO_SLOT, -1.);

struct HitReplay { met: Met, ray: vec3<f32>, valid: bool }
const NO_HIT_REPLAY =
    HitReplay(Met(MET_LIMIT, vec3(0), vec3(0.), vec3(0.), vec3(0.), 0u, 0., false), vec3(0.), false);
