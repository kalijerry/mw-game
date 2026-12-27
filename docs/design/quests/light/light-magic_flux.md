# 能量与祭坛（light:magic_flux）

共 33 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| light:f_g_decay | 衰谐堆 | light:m_furnace | 放置 decay_stack ×1 | 石英 ×8 |
| light:f_g_ash | 灰渣炉 | light:m_furnace | 放置 ash_burner ×1 | 石英 ×8 |
| light:f_g_leaf | 落叶炉 | light:m_furnace | 放置 leaf_burner ×1 | 石英 ×8 |
| light:f_reactor | 生质供给 | light:m_table | 放置 life_reactor ×1；持有 organic_waste ×16 | 石英 ×12 |
| light:f_g_chaff | 秸秆炉 | light:m_furnace | 放置 chaff_burner ×1 | 石英 ×8 |
| light:f_g_compost | 腐料炉 | light:m_furnace | 放置 compost_burner ×1 | 石英 ×8 |
| light:f_g_slag | 熔渣堆 | light:m_furnace | 放置 slag_stack ×1 | 石英 ×8 |
| light:f_g_thermal | 温差桩 | light:m_furnace | 放置 thermal_pile ×1 | 石英 ×8 |
| light:a_beam_signal | 光束接信号（可选） | light:more_power | 放置 beam_detector ×1；放置 beam_turntable ×1；放置 信号线 ×8 | 石英 ×16 |
| light:f_altar | 祭坛立起 | light:f_reactor | 放置 life_reactor ×1；放置 life_altar_core_t1 ×1 | 石英 ×12 |
| light:f_bank | 发生区成形 | light:f_g_chaff、light:f_g_leaf、light:f_g_compost、light:f_g_ash、light:f_g_slag、light:f_g_decay、light:f_g_thermal | 放置 chaff_burner 或 leaf_burner 或 compost_burner 或 ash_burner 或 slag_stack 或 decay_stack 或 thermal_pile ×8 | 石英 ×4 |
| light:f_beam | 隔空送能 | light:f_g_chaff、light:f_g_leaf、light:f_g_compost、light:f_g_ash、light:f_g_slag、light:f_g_decay、light:f_g_thermal | 放置 beam_relay ×4 | 石英 ×4 |
| light:f_lattice | 元胞阵发电 | light:f_g_chaff、light:f_g_leaf、light:f_g_compost、light:f_g_ash、light:f_g_slag、light:f_g_decay、light:f_g_thermal | 放置 lattice_core ×1；合成 lattice_cell ×32 | 石英 ×12 |
| light:f_g_blaze | 谐能发电机（可选） | light:f_reactor | 放置 essence_generator ×1 | 石英 ×8 |
| light:a_level | 区域整地 | light:f_bank、light:f_beam | 放置 area_leveler ×1 | iron_plate ×16 |
| light:a_grow | 区域催长 | light:f_bank、light:f_beam | 放置 area_grower ×1 | seed_coffee ×4 |
| light:f_rune_orb | 宝珠符文 | light:f_altar | 持有 life_altar_rune_orb ×2 | rune_blank ×4 |
| light:f_rune_speed | 灌注速度符文 | light:f_altar | 持有 life_altar_rune_speed ×4 | rune_blank ×4 |
| light:f_rune_cap | 灌注容量符文 | light:f_altar | 持有 life_altar_rune_capacity ×2 | rune_blank ×4 |
| light:f_blank | 灌注空白符文 | light:f_altar、light:w_marks | 持有 rune_blank ×16 | organic_waste ×8 |
| light:f_optics | 光路改造 | light:f_beam | 放置 beam_splitter 或 beam_detector 或 beam_turntable ×2；合成 beam_lens_long ×2 | 石英 ×8 |
| light:a_plant | 区域种植 | light:f_bank、light:f_beam | 放置 area_planter ×1 | 小麦种子 ×4 |
| light:a_place | 区域放置 | light:f_bank、light:f_beam | 放置 area_placer ×1 | iron_plate ×16 |
| light:f_g_blaze2 | 二级谐能发电机（可选） | light:f_g_blaze | 放置 essence_generator_t2 ×1 | 石英 ×16 |
| light:a_level_use | 区域整地开工 | light:a_level、light:f_bank | 持有 泥土 或 碎石 ×256 | organic_waste ×8 |
| light:a_grow_use | 区域催长开工 | light:a_grow、light:p_cash | 持有 produce_coffee 或 produce_tea 或 produce_cocoa 或 produce_grape ×128 | seed_grape ×4 |
| light:f_core2 | 二级核心 | light:f_rune_speed、light:f_rune_cap | 放置 life_altar_core_t2 ×1 | cloth ×16 |
| light:f_depot | 集中供料 | light:a_plant | 放置 work_depot ×1；放置 area_placer 或 area_leveler ×1 | iron_plate ×16 |
| light:a_plant_use | 区域种植开工 | light:a_plant、light:p_fields | 持有 小麦 ×128 | 小麦种子 ×4 |
| light:a_place_use | 区域放置开工 | light:a_place、light:f_bank | 放置 石楼梯 ×32 | organic_waste ×8 |
| light:f_estate | 自动庄园 | light:a_plant、light:p_green | 放置 area_planter ×1；放置 area_grower ×1；持有 小麦 或 produce_carrot 或 produce_potato 或 produce_rice ×128 | seed_rice ×4 |
| light:f_core3 | 三级核心 | light:f_core2、light:m_alloy_stock | 放置 life_altar_core_t3 ×1 | organic_waste ×8 |
| light:f_portable | 便携祭坛 | light:f_core2、light:l_cloth | 持有 life_altar_portable ×1 | cloth ×16 |
