//! 压坯和三种取向的致密核：由分级压机、约束烧结炉给出，不在配方表里。

use super::{Book, Way};
use mw_factory_host::dense_works::{Aim, DenseIds, HOT_SLEEVE, MATERIALS, SLEEVE};

const PRESS: &str = "dense_press";
const FURNACE: &str = "constraint_furnace";

pub(super) fn add(b: &mut Book<'_>) {
    for m in &MATERIALS {
        let blank = DenseIds::blank(m);
        for pure in [true, false] {
            let powder = DenseIds::powder(m, pure);
            // 三级慢压要级间去应力，不用磁体就能压成。
            let needs = [powder.as_str(), SLEEVE, PRESS, "relief_oven"];
            b.add(&blank, Way::Plant, &needs, "dense_press");
        }
        for aim in Aim::ALL.into_iter().filter(|&a| m.takes(a)) {
            let core = DenseIds::core(m, aim);
            b.add(&core, Way::Plant, &[&blank, FURNACE], "constraint_furnace");
        }
        b.add(
            HOT_SLEEVE,
            Way::Plant,
            &[&blank, FURNACE],
            "constraint_furnace",
        );
    }
}
