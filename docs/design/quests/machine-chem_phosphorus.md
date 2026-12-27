# 磷化工（machine:chem_phosphorus）

共 21 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:phos_ore | 磷灰石 |  | 持有 ore_apatite ×32 | iron_plate ×8 |
| machine:phos_powder | 磨矿 | machine:phos_ore | 机器产出 apatite_powder ×32 | powder_sulfur ×8 |
| machine:phos_concentrate | 浮选精矿 | machine:phos_powder | 机器产出 apatite_concentrate ×32 | flotation_reagent ×8 |
| machine:phos_raw_acid | 粗矿直接酸解 | machine:phos_powder | 机器产出 wet_phosphoric_acid 2000 毫升，用sulfuric_acid | lye ×8 |
| machine:phos_wet_acid | 湿法磷酸 | machine:phos_concentrate | 机器产出 wet_phosphoric_acid 8000 毫升 | pipe ×8 |
| machine:phos_dry | 焙干精矿 | machine:phos_concentrate | 机器产出 dry_apatite ×32 | firebrick ×8 |
| machine:phos_furnace | 黄磷电炉 | machine:phos_concentrate | 放置 phosphorus_furnace ×1 | cable_t3 ×8 |
| machine:phos_purify | 净化磷酸 | machine:phos_wet_acid | 机器产出 phosphoric_acid 4000 毫升，用wet_phosphoric_acid | lye ×8 |
| machine:phos_gypsum | 处理磷石膏 | machine:phos_wet_acid | 交付 gypsum ×128 | 细沙 ×16 |
| machine:phos_fert | 复合肥 | machine:phos_wet_acid | 机器产出 fertilizer_rich ×32 | iron_plate ×8 |
| machine:phos_smelt | 炼出黄磷 | machine:phos_furnace、machine:phos_dry | 机器产出 yellow_phosphorus 4000 毫升 | coke ×16 |
| machine:phos_supply | 复合肥常供 | machine:phos_fert | 交付 fertilizer_rich ×128 | fertilizer_rich ×16 |
| machine:phos_dry_loop | 尾气回烧 | machine:phos_smelt | 机器产出 furnace_off_gas 8000 毫升 | pipe ×16 |
| machine:phos_burn | 热法磷酸 | machine:phos_smelt | 机器产出 phosphoric_acid 4000 毫升，用yellow_phosphorus | iron_tube ×8 |
| machine:phos_slag | 炉渣进水泥 | machine:phos_smelt | 交付 slag ×64 | 石灰岩 ×16 |
| machine:phos_antiscale | 锅炉防垢剂 | machine:phos_purify | 机器产出 sodium_phosphate ×16 | lye ×8 |
| machine:phos_retardant | 阻燃剂 | machine:phos_purify | 机器产出 flame_retardant ×16 | plate_rubber ×8 |
| machine:phos_boiler_gas | 尾气烧锅炉 | machine:phos_dry_loop | 机器产出 steam 8000 毫升，用furnace_off_gas | iron_plate ×8 |
| machine:phos_ferro | 收集磷铁 | machine:phos_smelt | 机器产出 ferrophosphorus ×16 | 石灰岩 ×8 |
| machine:phos_treated | 防垢剂常供 | machine:phos_antiscale | 交付 sodium_phosphate ×32 | pipe ×8 |
| machine:phos_cable | 阻燃电缆 | machine:phos_retardant | 交付 cable_t4 ×32 | circuit ×8 |
