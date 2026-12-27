# 农田与树场（light:farm_fields）

共 32 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| light:p_start | 开一片地 | light:first_order | 持有 木锄 或 石锄 或 铜锄 或 铁锄 ×1；持有 小麦种子 ×8 | seed_rye ×4 |
| light:p_can | 洒水壶（可选） | light:p_water | 持有 tool_watering_can ×1 | 堆肥 ×8 |
| light:p_woods | 树场 | light:p_start | 持有 橡树苗 或 桦树苗 或 松树苗 ×16；持有 原木 ×64 | iron_plate ×16 |
| light:p_feed_soil | 养地 | light:p_start | 放置 composter ×1；持有 堆肥 或 fertilizer ×24 | seed_coffee ×4 |
| light:p_fields | 四样口粮 | light:p_start | 持有 小麦 或 produce_rye 或 produce_rice 或 produce_maize 或 produce_barley ×64 | 小麦种子 ×4 |
| light:p_veg | 菜园 | light:p_start | 持有 produce_carrot 或 produce_cabbage 或 produce_potato 或 produce_bean 或 produce_pumpkin 或 produce_tomato 或 produce_chili 或 produce_cucumber 或 produce_garlic 或 produce_leek 或 produce_beet ×96 | produce_herb ×4 |
| light:p_water | 引水 | light:p_start | 放置 rain_catcher ×4 | 桶 ×4 |
| light:p_transplant | 浆果丛搬回家（可选） | light:p_start | 持有 tool_transplant_spade ×1；交付 浆果 ×32 | 堆肥 ×16 |
| light:p_nursery | 育苗 | light:p_woods | 放置 nursery_t2 ×1；持有 sapling_fruit 或 sapling_citrus 或 sapling_nut 或 sapling_maple ×4 | 铁锭 ×8 |
| light:p_mill_wood | 省料出板 | light:p_woods | 放置 sawmill_t1 ×1；持有 木板 ×128 | iron_plate ×16 |
| light:p_cash | 经济作物 | light:p_feed_soil | 持有 produce_coffee 或 produce_tea 或 produce_hops 或 produce_grape 或 produce_cane 或 produce_cocoa 或 produce_peanut ×64 | seed_coffee ×4 |
| light:p_fibre | 杂项作物 | light:p_feed_soil | 持有 produce_flax 或 produce_cotton 或 produce_bamboo 或 produce_cactus 或 produce_glowcap 或 produce_herb 或 produce_shroom 或 produce_sunseed ×64 | produce_chili ×4 |
| light:p_mill | 成批磨粉 | light:p_fields | 放置 磨坊 ×1；持有 flour_wheat 或 flour_rye 或 flour_rice 或 flour_maize 或 flour_barley ×64 | produce_rice ×8 |
| light:p_cross | 架起杂交架 | light:p_fields、light:p_veg | 合成 作物架 ×16；持有 小麦 或 produce_rye 或 produce_rice 或 produce_maize 或 produce_barley 或 produce_carrot 或 produce_cabbage 或 produce_potato 或 produce_bean 或 produce_pumpkin 或 produce_tomato 或 produce_chili 或 produce_cucumber 或 produce_garlic 或 produce_leek 或 produce_beet ×128 | bone_meal ×8 |
| light:p_frame | 划定农区 | light:p_water | 持有 farm_frame ×16 | 小麦种子 ×4 |
| light:p_supply | 常备：谷物供货（可选） | light:p_fields | 交付 小麦 或 produce_rye 或 produce_rice 或 produce_maize 或 produce_barley ×64 | bone_meal ×8 |
| light:p_supply_veg | 常备：蔬菜供货（可选） | light:p_veg | 交付 produce_carrot 或 produce_cabbage 或 produce_potato 或 produce_bean 或 produce_pumpkin 或 produce_tomato 或 produce_chili 或 produce_cucumber 或 produce_garlic 或 produce_leek 或 produce_beet ×64 | 堆肥 ×8 |
| light:p_probe | 土壤探针（可选） | light:p_water | 持有 tool_soil_probe ×1 | fertilizer ×8 |
| light:p_fiber_patch | 纤维草地（可选） | light:p_transplant | 持有 tool_transplant_spade ×1；持有 植物纤维 ×128 | bone_meal ×16 |
| light:p_syrup | 接枫糖 | light:p_nursery | 放置 sap_tap ×4；持有 syrup_maple ×16 | flour_wheat ×8 |
| light:p_auto_wood | 树场入网 | light:p_mill_wood | 放置 vault_port_in ×1；放置 sawmill_t1 ×1；持有 木板 ×256 | iron_plate ×16 |
| light:p_dry | 调味料 | light:p_veg、light:p_fibre | 放置 drying_rack ×1；持有 spice_herb 或 spice_chili ×16 | tea_dried ×4 |
| light:p_green | 温室投产 | light:p_cross、light:p_water、light:p_feed_soil | 放置 greenhouse_t3 或 greenhouse_t4 ×1 | 石英 ×4 |
| light:p_auto | 大田入网 | light:p_frame、light:p_fields | 放置 vault_port_in ×1；放置 储物箱 ×1；持有 小麦 或 produce_rye 或 produce_rice 或 produce_maize 或 produce_barley ×256 | seed_rice ×4 |
| light:p_resin | 刮树脂（可选） | light:p_woods | 持有 tool_scraper ×1；持有 resin ×24 | 橡树苗 ×8 |
| light:p_dry_line | 晾架连做（可选） | light:p_dry | 机器产出 spice_herb ×64；放置 漏斗 ×2 | produce_herb ×16 |
| light:p_green_crop | 温室收成 | light:p_green、light:p_cash | 交付 produce_coffee 或 produce_tea 或 produce_hops 或 produce_grape 或 produce_cane 或 produce_cocoa 或 produce_peanut ×128 | seed_grape ×4 |
| light:p_compost_bees | 蜂场回田（可选） | light:p_auto | 机器产出 fertilizer ×64；机器产出 bone_meal ×128 | 堆肥 ×16 |
| light:p_mill_line | 自动磨坊（可选） | light:p_mill | 放置 磨坊 ×1；放置 漏斗 ×2；放置 储物箱 ×2；机器产出 flour_rye ×128 | 铁锭 ×8 |
| light:p_manager | 农场管理器（可选） | light:p_frame、light:p_green | 放置 farm_manager_t2 ×1；放置 farm_frame ×8 | fertilizer ×8 |
| light:p_manager_crop | 管理器：作物区（可选） | light:p_manager | 交付 小麦 或 produce_rye 或 produce_rice 或 produce_maize 或 produce_barley 或 produce_potato 或 produce_carrot ×256 | 堆肥 ×32 |
| light:p_manager_tree | 管理器：树区（可选） | light:p_manager_crop | 交付 原木 或 桦木原木 或 松木原木 或 log_maple ×128；持有 橡树苗 或 桦树苗 或 松树苗 ×8 | fertilizer ×16 |
