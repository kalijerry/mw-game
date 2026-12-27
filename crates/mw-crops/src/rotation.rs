//! 露天田地的连作病害、轮作增产和纤维草富集。只在成熟收获时结算。
use crate::Traits;

/// 同种第三茬起，抗性不足五点的植株因病减产一件。换种首茬多收一件。
pub fn field_yield(base: u32, resistance: u8, repeats: u8, cultivated: bool) -> u32 {
    let base = base.max(1);
    match repeats {
        0 if cultivated => base.saturating_add(1),
        2.. if resistance < 5 => (base - 1).max(1),
        _ => base,
    }
}

/// 产量和抗性经选育的纤维草，成熟采收时按耕地下方的矿层额外富集一份金属粉。
pub fn mineral_fiber(crop: &str, traits: Traits, substrate: Option<&str>) -> Option<&'static str> {
    if crop != "fiber" || traits.fruit < 8 || traits.resist < 5 {
        return None;
    }
    match substrate? {
        "base:ore_iron" => Some("iron_dust"),
        "base:ore_copper" => Some("copper_dust"),
        _ => None,
    }
}
