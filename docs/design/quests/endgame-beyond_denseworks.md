# 致密核多步链（endgame:beyond_denseworks）

共 29 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| endgame:dw_classify | 超细粉 |  | 机器产出 superfine_iron ×280 | iron_dust ×64 |
| endgame:dw_deoxidize | 去氧 | endgame:dw_classify | 机器产出 clean_iron ×1000 | copper_dust ×64 |
| endgame:dw_sleeve | 粉套 | endgame:dw_classify | 持有 powder_sleeve ×4 | plate_steel ×16 |
| endgame:dw_crystal | 晶体酸洗 | endgame:dw_classify | 机器产出 clean_quartz ×504 | powder_quartz ×64 |
| endgame:dw_mineral | 水里淘矿粉 | endgame:dw_classify | 机器产出 clean_basalt ×520 | basalt_dust ×64 |
| endgame:dw_polymer | 液氮冷磨 | endgame:dw_classify | 机器产出 clean_resin ×510 | powder_resin ×64 |
| endgame:dw_press | 分级压机 | endgame:dw_deoxidize、endgame:dw_sleeve | 放置 dense_press ×1；放置 relief_oven ×1 | plate_steel ×16 |
| endgame:dw_acid | 废酸有去处 | endgame:dw_crystal | 机器产出 sulfuric_acid 3000 毫升，用spent_acid | 石灰岩 ×16 |
| endgame:dw_energy | 煤脱灰 | endgame:dw_crystal | 机器产出 clean_coal ×1008 | powder_coal ×64 |
| endgame:dw_ordinary | 不提纯也能压（可选） | endgame:dw_press | dense:ordinary ×2 | iron_dust ×64 |
| endgame:dw_slow | 三级慢压 | endgame:dw_press | dense:slow ×1 | clean_iron ×200 |
| endgame:dw_furnace | 约束烧结炉 | endgame:dw_press | 放置 constraint_furnace ×1 | cooling_water_main ×8 |
| endgame:dw_oven | 再贴一座退火炉 | endgame:dw_slow | 放置 relief_oven ×2 | plate_steel ×16 |
| endgame:dw_storage | 第一枚储能核 | endgame:dw_slow、endgame:dw_furnace | dense:storage ×1 | powder_sleeve ×2 |
| endgame:dw_quench | 热套回水 | endgame:dw_storage | 机器产出 powder_sleeve ×8，用powder_sleeve_hot | copper_plate ×16 |
| endgame:dw_families | 五族汇流 | endgame:dw_storage、endgame:dw_acid、endgame:dw_mineral、endgame:dw_polymer、endgame:dw_energy | 持有 dense_core_iron ×1；持有 dense_core_quartz ×1；持有 dense_core_basalt ×1；持有 dense_core_resin ×1；持有 dense_core_coal ×1 | powder_sleeve ×4 |
| endgame:dw_magnet | 压机用上强磁场 | endgame:dw_slow | dense:fast ×1 | clean_copper ×200 |
| endgame:dw_repress | 回压救回来（可选） | endgame:dw_storage | dense:repressed ×1 | clean_copper ×100 |
| endgame:dw_bearing | 承重向 | endgame:dw_storage | dense:bearing ×2 | powder_sleeve ×2 |
| endgame:dw_thermal | 导热向 | endgame:dw_storage | dense:thermal ×2 | powder_sleeve ×2 |
| endgame:dw_unseal | 拆开致密核（可选） | endgame:dw_storage | 放置 dense_core_unsealer ×1 | powder_sleeve ×1 |
| endgame:dw_skip_relief | 有场就省退火（可选） | endgame:dw_magnet | dense:unrelieved ×4 | clean_iron ×200 |
| endgame:dw_drill | 批量钻机 | endgame:dw_bearing | 放置 bulk_drill_t1 ×1 | clean_coal ×200 |
| endgame:dw_bulk_furnace | 并行熔炉 | endgame:dw_thermal | 放置 bulk_furnace_t1 ×1 | clean_tin ×200 |
| endgame:dw_swap | 一条线换着烧（可选） | endgame:dw_bearing、endgame:dw_thermal | dense:realigned ×4 | powder_sleeve ×2 |
| endgame:dw_clean | 离磁敏设备远点 | endgame:dw_storage、endgame:dw_magnet | dense:clean ×16 | mu_panel ×2 |
| endgame:dw_dedicated | 各走各的专线 | endgame:dw_drill、endgame:dw_bulk_furnace | 放置 constraint_furnace ×2；dense:bearing ×12；dense:thermal ×12 | cooling_water_main ×8 |
| endgame:dw_volume | 压机连着压 | endgame:dw_magnet、endgame:dw_oven、endgame:dw_quench | dense:fast ×32 | clean_nickel ×200 |
| endgame:dw_reserve | 致密核常供（可选） | endgame:dw_families、endgame:dw_clean | 交付 dense_core_iron ×2；交付 dense_core_gold ×2；交付 dense_core_sulfur ×2；交付 dense_core_coal ×2 | powder_sleeve ×4 |
