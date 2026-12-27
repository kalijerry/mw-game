//! 工厂总表。一行一座，单独成文件是为了两边同时加厂时能自动合并（见 `.gitattributes`）。
use super::*;

/// 全部工厂。下标就是厂房类型编号。
pub(super) const PLANTS: &[&Plant] = &[
    &silicon::PLANT,
    &steel::PLANT,
    &nuclear::PLANT,
    &pack::PLANT,
    &refinery::PLANT,
    &battery::PLANT,
    &car::PLANT,
    &alum::PLANT,
    &glass::PLANT,
    &ship::PLANT,
    &copper::PLANT,
    &pcb::PLANT,
    &water::PLANT,
    &cement::PLANT,
    &solar::PLANT,
    &display::PLANT,
    &robot::PLANT,
    &rocket::PLANT,
    &air::PLANT,
    &datacenter::PLANT,
    &bio::PLANT,
    &nano::PLANT,
    &additive::PLANT,
    &composite::PLANT,
    &isotope::PLANT,
    &beam::PLANT,
    &welding::PLANT,
    &paper::PLANT,
];
