# 焦化与炼钢（machine:coking）

共 16 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:co_wash | 洗煤 | machine:m_washer | 持有 washed_coal ×32 | 煤块 ×16 |
| machine:co_oven | 焦炉 | machine:rf_firebrick | 放置 coke_oven ×1 | washed_coal ×16 |
| machine:co_battery | 焦炉组 | machine:co_oven、machine:co_wash | 放置 coke_oven ×4；放置 pipe ×16 | iron_plate ×16 |
| machine:co_gasboiler | 煤气锅炉 | machine:co_oven | 放置 gas_boiler ×1 | pipe ×8 |
| machine:co_bulk | 焦炭供货 | machine:co_battery | 交付 coke ×128 | 煤块 ×64 |
| machine:co_blast | 炼铁高炉 | machine:co_oven、machine:rf_firebrick | 放置 iron_blast_furnace ×1 | 石灰岩 ×16 |
| machine:co_stove | 热风炉 | machine:co_blast、machine:rf_silica | 放置 hot_stove ×1 | coke ×16 |
| machine:co_slag | 矿渣 | machine:co_blast | 持有 slag ×32 | 铁矿 ×16 |
| machine:co_smelter_hot | 热锭冷却 | machine:rf_liner1 | 持有 hot_iron_ingot ×8 | 铁矿 ×12 |
| machine:co_ladle | 脱硫 | machine:co_blast | 放置 desulfur_ladle ×1 | 石灰岩 ×16 |
| machine:co_slagcrete | 矿渣混凝土 | machine:co_slag | 放置 concrete ×64 | iron_plate ×16 |
| machine:co_converter | 酸性转炉 | machine:co_ladle、machine:co_stove、machine:rf_silica | 放置 acid_converter ×1 | 石灰岩 ×16 |
| machine:co_mould | 铸钢锭 | machine:co_converter | 放置 ingot_mould ×1 | brick ×8 |
| machine:co_basic | 碱性转炉 | machine:co_converter、machine:rf_magbrick | 放置 steel_converter ×1 | 石灰岩 ×32 |
| machine:co_steel | 整线出钢 | machine:co_mould | 交付 ingot_steel ×64 | plate_brass ×16 |
| machine:co_balls | 研磨球 | machine:co_steel | 持有 grinding_ball ×16 | 铁矿 ×32 |
