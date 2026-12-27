# 外域与浮礁（base:outer）

共 26 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| base:outer_materials | 三种防护料 |  | 持有 mat_insulating_foam ×4；持有 mat_seal_gasket ×4；持有 mat_shield_lead_alloy ×2 | cloth ×8 |
| base:outer_core | 防护服主体 | base:outer_materials | 合成 suit_helmet ×1；合成 suit_core ×1 | 玻璃 ×8 |
| base:outer_near_parts | 隔热与密封 | base:outer_core | 合成 suit_insulation ×1；合成 suit_seal ×1 | mat_seal_gasket ×2 |
| base:outer_near_adapters | 舱的适配件 | base:outer_materials | 合成 adapter_insulation ×1；合成 adapter_sealed ×1 | plate_aluminum ×8 |
| base:outer_near_pad | 近外域控制台 | base:outer_near_adapters | 放置 近外域控制台 ×1 | coke ×16 |
| base:outer_gauge | 额度读得见 | base:outer_near_parts | 合成 suit_gauge ×1 | suit_recharge_pack ×2 |
| base:outer_near_visit | 第一次离开本土 | base:outer_near_pad、base:outer_near_parts | 抵达 base:near | suit_recharge_pack ×2 |
| base:outer_fuel_cell | 装填航段燃料 | base:outer_near_pad | 交付 fuel_cell ×4 | oxidizer ×8 |
| base:outer_packs | 补给包备在身上 | base:outer_gauge | 持有 suit_recharge_pack ×8 | plate_aluminum ×8 |
| base:outer_near_supply | 近外域采样供货 | base:outer_near_visit | 交付 harvest_near_spore ×8；交付 harvest_near_rime ×8 | mat_seal_gasket ×4；mat_insulating_foam ×4 |
| base:outer_regolith | 就地取材 | base:outer_near_visit | 挖掘 regolith_t1 ×32 | 碎石 ×32 |
| base:outer_homing | 回舱信号器 | base:outer_packs | 合成 capsule_homing ×1 | coke ×16 |
| base:outer_shield | 第一层屏蔽 | base:outer_near_visit | 合成 suit_shield_t1 ×1；合成 adapter_shield_t1 ×1 | mat_shield_lead_alloy ×2 |
| base:outer_far_pad | 远外域控制台 | base:outer_shield | 放置 远行舱控制台 ×1 | coke ×32 |
| base:outer_reef_pad | 浮礁带 | base:outer_shield | 放置 浮礁控制台 ×1；抵达 base:reef | reef_bridge_plank ×32 |
| base:outer_far_visit | 热而无气 | base:outer_far_pad | 抵达 base:far | suit_recharge_pack ×4 |
| base:outer_reef_bridge | 搭桥 | base:outer_reef_pad | 放置 reef_bridge_plank ×32 | reef_bridge_plank ×32 |
| base:outer_far_supply | 远外域供货 | base:outer_far_visit | 交付 harvest_far_ash ×8；交付 harvest_far_slag ×8 | suit_recharge_pack ×4 |
| base:outer_slag | 熔渣岩 | base:outer_far_visit | 挖掘 slag_rock ×32 | 碎石 ×32 |
| base:outer_reef_tap | 从能量簇取电 | base:outer_reef_pad | 合成 handheld_tap ×1；交付 cell_t1 ×4 | cell_t1_empty ×4 |
| base:outer_reef_supply | 三礁特产 | base:outer_reef_bridge | 交付 harvest_reef_crystal ×4；交付 harvest_reef_slag ×4；交付 harvest_reef_tundra ×4 | suit_recharge_pack ×4 |
| base:outer_shield_two | 二级屏蔽 | base:outer_reef_supply | 合成 suit_shield_t2 ×1；合成 adapter_shield_t2 ×1 | mat_insulating_foam ×4 |
| base:outer_deep_pad | 深外域控制台 | base:outer_shield_two、base:outer_far_visit | 放置 深外域控制台 ×1 | coke ×32 |
| base:outer_deep_visit | 走到最远处 | base:outer_deep_pad | 抵达 base:deep | suit_recharge_pack ×4 |
| base:outer_shield_three | 三级屏蔽 | base:outer_deep_pad | 合成 suit_shield_t3 ×1 | suit_recharge_pack ×4 |
| base:outer_deep_supply | 辉苔供货 | base:outer_deep_visit | 交付 harvest_deep_glow ×8 | suit_recharge_pack ×8 |
