//! 记录谐木苗床的收获与擦洗回收，不把种苗登记成野生掉落。
use super::{Book, Way};

pub(super) fn add(b: &mut Book<'_>) {
    const LOG: &str = "harmony_wood_log";
    for (seed, product) in [
        ("harmony_wood_sapling", LOG),
        ("crop_seed_rigid", "quartz"),
        ("crop_seed_flow", "glass"),
        ("crop_seed_blaze", "coal"),
        ("crop_seed_decay", "sulfur"),
    ] {
        b.add(product, Way::Farm, &[LOG, seed], "garden");
        b.add("organic_waste", Way::Farm, &[LOG, seed], "garden");
    }
    b.add(
        "repair_paste_infused",
        Way::Interact,
        &[LOG, "crop_seed_decay", "cleansing_cloth"],
        "garden_clean",
    );
}
