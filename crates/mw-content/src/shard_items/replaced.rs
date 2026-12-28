//! 被所属时代的新配方顶替的旧配方：先从目录里撤下旧的，再接上新的。

use mw_items::{Catalog, DataError};

mod cable;
mod core_fuel;
mod driveworks;
mod driveworks5;
mod driveworks_heat;
mod electric_process;
pub use electric_process::electric_byproducts;
mod generator;
mod hauling;
mod insulation;
mod machining;
mod motor;
mod photomask;
mod plating;
mod stainless;
mod vault_ordering;
mod vault_silicon;
mod wafer_scrap;
mod well_drilling;
mod winder;

/// 逐组替换。缺新材料的组保持原样，所以只装部分内容时仍做得出来。
pub(super) fn apply(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    vault_silicon::press_from_boules(catalog, exists)?;
    vault_ordering::wait_for_chips(catalog, exists)?;
    core_fuel::fill_with_uranium(catalog, exists)?;
    photomask::coat_blanks(catalog, exists)?;
    wafer_scrap::crush_fines(catalog, exists)?;
    generator::wait_for_brass(catalog, exists)?;
    cable::wait_for_brass(catalog, exists)?;
    winder::move_cable(catalog, exists)?;
    insulation::wait_for_rubber(catalog, exists)?;
    electric_process::split_steps(catalog, exists)?;
    stainless::refine_stainless(catalog, exists)?;
    well_drilling::add_drilling(catalog, exists)?;
    motor::wind_motors(catalog, exists)?;
    plating::smelt_sludge(catalog, exists)?;
    machining::add_machining(catalog, exists)?;
    driveworks::add_driveworks(catalog, exists)?;
    driveworks5::add_driveworks5(catalog, exists)?;
    driveworks_heat::add_driveworks_heat(catalog, exists)?;
    hauling::wait_for_brass(catalog, exists)
}
