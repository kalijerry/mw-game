# 盐田与淡化（machine:saltworks）

共 15 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:sw_intake | 取海水 |  | 放置 sea_intake ×1 | pipe ×8 |
| machine:sw_pan | 第一口蒸发池 | machine:sw_intake | 放置 salt_pan ×1 | brick ×16 |
| machine:sw_cement | 石膏进水泥 | machine:sw_gypsum | 交付 gypsum ×32 | cement ×8 |
| machine:sw_gypsum | 石膏沉底 | machine:sw_pan | 持有 gypsum ×8 | 细沙 ×16 |
| machine:sw_still | 蒸馏淡化 | machine:sw_intake | 放置 sea_distiller ×1 | circuit ×4 |
| machine:sw_cartridge | 反渗透滤芯 | machine:sw_intake | 持有 ro_cartridge ×4 | glass_fiber ×8 |
| machine:sw_crystal | 结晶池 | machine:sw_pan | 放置 crystal_pan ×1 | 木板 ×16 |
| machine:sw_evaporator | 蒸汽蒸发器 | machine:sw_crystal | 放置 sea_evaporator ×1 | plate_brass ×4 |
| machine:sw_distilled | 超纯水的原料 | machine:sw_still | 机器产出 distilled_water 16000 毫升 | 玻璃 ×8 |
| machine:sw_ro | 反渗透 | machine:sw_cartridge | 放置 ro_unit ×1 | plate_stainless ×4 |
| machine:sw_field | 一片盐田 | machine:sw_salt | 放置 salt_pan ×8 | brick ×32 |
| machine:sw_salt | 晒出食盐 | machine:sw_crystal | 持有 salt ×32 | iron_plate ×8 |
| machine:sw_outfall | 排水口离远点 | machine:sw_ro | 放置 sea_outfall ×1 | pipe ×6 |
| machine:sw_chlorine | 盐供化工 | machine:sw_salt | 交付 salt ×64 | pipe ×8 |
| machine:sw_reject | 浓水回盐田 | machine:sw_ro、machine:sw_salt | 机器产出 sea_concentrate 32000 毫升 | salt ×16 |
