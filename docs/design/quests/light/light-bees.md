# 蜂场（light:bees）

共 44 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| light:b_start | 第一批蜂巢 | light:first_order | 持有 comb_field ×4 | mutagen ×1 |
| light:b_frames_set | 成套备框（可选） | light:b_fr_yield、light:b_fr_life、light:b_fr_stable | 持有 hive_frame_yield ×4；持有 hive_frame_life ×4；持有 hive_frame_stable ×4 | beeswax ×8 |
| light:b_yard | 开场养蜂 | light:b_start | 放置 apiary_wood ×4；持有 comb_field ×8 | iron_plate ×16 |
| light:b_modules_set | 模块备货（可选） | light:b_md_stable、light:b_md_sieve、light:b_md_pollinate | 持有 apiary_module_stable ×2；持有 apiary_module_sieve ×2；持有 apiary_module_pollinate ×2 | honey ×16 |
| light:b_spin | 离心出料 | light:b_yard | 放置 centrifuge_t1 ×1；持有 comb_field 或 comb_frost 或 comb_marsh 或 comb_deep 或 comb_sugar 或 comb_milk 或 comb_wax 或 comb_fruit 或 comb_seed 或 comb_compost 或 comb_bone 或 comb_oil 或 comb_ferment 或 comb_amber 或 comb_silk 或 comb_dye_red 或 comb_dye_blue ×32 | 铁锭 ×12 |
| light:b_honey | 蜂蜜与花粉 | light:b_yard | 持有 honey ×32；持有 pollen_cluster ×4 | sawdust ×8 |
| light:b_field_side | 蜂箱挨着田（可选） | light:b_md_pollinate | 放置 apiary_wood ×2；放置 作物架 ×8 | pollen_cluster ×4 |
| light:b_auto_comb | 蜂巢入网 | light:b_spin | 放置 vault_port_in ×1；放置 储物箱 ×1；持有 comb_field 或 comb_frost 或 comb_marsh 或 comb_deep 或 comb_sugar 或 comb_milk 或 comb_wax 或 comb_fruit 或 comb_seed 或 comb_compost 或 comb_bone 或 comb_oil 或 comb_ferment 或 comb_amber 或 comb_silk 或 comb_dye_red 或 comb_dye_blue ×128 | iron_plate ×16 |
| light:b_marsh | 沼泽品系 | light:b_spin | 持有 comb_marsh ×8；持有 peat ×48 | beeswax ×4 |
| light:b_frost | 霜晶品系 | light:b_spin | 持有 comb_frost ×8；持有 ice_shard ×48 | beeswax ×4 |
| light:b_wax | 攒蜂蜡 | light:b_spin | 持有 beeswax ×16 | mutagen ×4 |
| light:b_supply | 常备：蜂巢供货（可选） | light:b_spin | 交付 comb_field 或 comb_frost 或 comb_marsh 或 comb_deep 或 comb_sugar 或 comb_milk 或 comb_wax 或 comb_fruit 或 comb_seed 或 comb_compost 或 comb_bone 或 comb_oil 或 comb_ferment 或 comb_amber 或 comb_silk 或 comb_dye_red 或 comb_dye_blue ×64 | 木板 ×32 |
| light:b_supply_honey | 常备：蜂蜜供货（可选） | light:b_honey | 交付 honey ×32 | beeswax ×4 |
| light:b_deep | 洞穴品系 | light:b_spin | 持有 comb_deep ×8；持有 produce_shroom ×48 | beeswax ×4 |
| light:b_auto_spin | 离心供料 | light:b_auto_comb | 放置 vault_port_out ×1；放置 储物箱 ×1；放置 centrifuge_t1 ×2 | iron_plate ×16 |
| light:b_md_pollinate | 授粉模块 | light:b_wax | 持有 apiary_module_pollinate ×1 | 铁锭 ×16 |
| light:b_md_stable | 稳定模块 | light:b_wax | 持有 apiary_module_stable ×1 | 铁锭 ×16 |
| light:b_fr_climate | 调温蜂框 | light:b_wax | 持有 hive_frame_climate ×1 | beeswax ×4 |
| light:b_fr_yield | 增产蜂框 | light:b_wax | 持有 hive_frame_yield ×1 | 铜锭 ×4 |
| light:b_breed_kit | 育种器具 | light:b_wax、light:b_honey | 持有 hive_frame_mutate ×2；持有 apiary_module_mutate ×1 | mutagen ×1 |
| light:b_fr_life | 延寿蜂框 | light:b_wax | 持有 hive_frame_life ×1 | beeswax ×8 |
| light:b_fr_stable | 稳定蜂框 | light:b_wax | 持有 hive_frame_stable ×1 | 铁锭 ×4 |
| light:b_fr_humid | 调湿蜂框 | light:b_wax | 持有 hive_frame_humid ×1 | beeswax ×4 |
| light:b_md_sieve | 筛粉模块 | light:b_wax | 持有 apiary_module_sieve ×1 | 铜锭 ×4 |
| light:b_sugar | 甜蜜品系 | light:b_spin、light:b_breed_kit | 持有 comb_sugar ×8；持有 sugar ×48 | mutagen ×1 |
| light:b_milk | 乳白品系 | light:b_spin、light:b_breed_kit | 持有 comb_milk ×8 | mutagen ×1 |
| light:b_fruit | 果香品系 | light:b_sugar | 持有 comb_fruit ×8；持有 fruit_puree ×48 | mutagen ×1 |
| light:b_seed | 谷籽品系 | light:b_sugar | 持有 comb_seed ×8；持有 seed_bag_wild ×48 | mutagen ×1 |
| light:b_compost | 腐熟品系 | light:b_milk | 持有 comb_compost ×8；持有 fertilizer ×48；放置 composter ×1 | mutagen ×1 |
| light:b_wax_up | 蜡质成系 | light:b_sugar | 持有 comb_wax ×32 | mutagen ×1 |
| light:b_ferment | 酒香蜂 | light:b_seed | 持有 comb_ferment ×16 | beeswax ×4 |
| light:b_blue | 蓝彩品系 | light:b_seed、light:b_fruit | 持有 comb_dye_blue ×8；持有 蓝色染料 ×48；放置 蓝花 ×1 | 蓝花 ×4 |
| light:b_red | 赤彩品系 | light:b_seed、light:b_fruit | 持有 comb_dye_red ×8；持有 红色染料 ×48；放置 红花 ×1 | 红花 ×4 |
| light:b_bone | 骨质品系 | light:b_compost | 持有 comb_bone ×8；持有 bone_meal ×48 | beeswax ×4 |
| light:b_oil | 产油蜂 | light:b_seed | 持有 comb_oil ×16 | iron_plate ×16 |
| light:b_amber | 树脂蜂 | light:b_wax_up、light:p_woods | 持有 comb_amber ×16；放置 log_resin ×1 | iron_plate ×16 |
| light:b_silk | 吐丝蜂 | light:b_wax_up、light:b_seed | 持有 comb_silk ×16 | mutagen ×1 |
| light:b_o_wax | 蜂蜡出料 | light:b_wax_up | 交付 beeswax ×48 | comb_wax ×4 |
| light:b_yard_big | 成片蜂场 | light:b_oil、light:b_amber | 放置 apiary_wood ×16；放置 centrifuge_t1 ×3 | iron_plate ×16 |
| light:b_core | 三种功能蜂 | light:b_oil、light:b_amber、light:b_silk | 持有 comb_oil ×32；持有 comb_amber ×32；持有 comb_silk 或 comb_dye_red 或 comb_dye_blue ×32 | mutagen ×1 |
| light:b_o_amber | 树脂出料 | light:b_amber | 持有 resin ×48 | comb_amber ×4 |
| light:b_o_silk | 丝线出料 | light:b_silk | 持有 silk_thread ×48 | comb_silk ×4 |
| light:b_auto_all | 全线无人看管 | light:b_auto_spin、light:b_core | 放置 apiary_wood ×24；放置 centrifuge_t1 ×4；放置 vault_port_in ×3 | iron_plate ×16 |
| light:b_prep | 核心备料：蜂群 | light:b_core、light:b_wax_up | 持有 comb_wax ×16；持有 comb_silk ×8；持有 comb_amber ×8；持有 honey ×32 | comb_field ×4 |
