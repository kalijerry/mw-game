//! 载具场景：车、飞艇、飞机停在地上，船停在水池里；卡车前方有一座装卸货的站台。

use crate::hosted::{at, fill, settle};
use anyhow::Result;
use mw_network::authority::Scene;
use mw_world::BlockPos;

pub(crate) fn vehicles(scene: &mut Scene<'_>) -> Result<()> {
    // 各停各的，前面都空着。跑道用天然石头铺，和地面一样不会被当成载具的一部分。
    fill(scene, -56..=-30, -1..=0, -90..=-10, "water")?;
    fill(scene, 37..=43, 0..=0, -110..=-4, "stone")?;
    let parked = [
        ("car", -14, -14),
        ("boat", -43, -19),
        ("airship", 6, -44),
        ("plane", 40, -14),
        ("truck", crate::dock::TRUCK[0], crate::dock::TRUCK[1]),
    ];
    for (kind, x, z) in parked {
        // 地是平的，停在地面上一格。
        let [x, y, z] = at(x, 1, z);
        let spot = BlockPos::new(x, y, z);
        mw_showcase::park_named(scene, spot, kind)?;
        settle(scene, 5)?;
    }
    crate::dock::station(scene)
}
