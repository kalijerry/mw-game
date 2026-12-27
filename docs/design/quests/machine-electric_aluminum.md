# 电气时代：铝（machine:electric_aluminum）

共 27 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:bauxite | 铝土矿 |  | 持有 ore_bauxite ×64 | 石灰岩 ×8 |
| machine:digester | 碱法溶出 | machine:bauxite | 放置 mixer_t2 ×1 | lye ×4 |
| machine:alumina | 煅烧氧化铝 | machine:digester | 持有 alumina ×16 | coke ×8 |
| machine:anode | 阳极块 | machine:digester | 持有 anode_block ×8 | coke ×8 |
| machine:red_mud | 赤泥不能堆 | machine:digester | 持有 leach_residue ×16 | 石灰岩 ×8 |
| machine:alum_digester | 铝厂：溶出槽 | machine:alumina | 放置 alum_digester_t4 ×1 | ore_bauxite ×32 |
| machine:lye_loop | 碱液回头用（可选） | machine:red_mud | 交付 lye ×48 | ore_bauxite ×32 |
| machine:alum_precipitator | 铝厂：分解槽 | machine:alum_digester | 放置 alum_precipitator_t4 ×1 | lye ×8 |
| machine:ingot | 第一批铝锭 | machine:alumina、machine:anode | 持有 ingot_aluminum ×16 | coke ×8 |
| machine:rod | 铝杆 | machine:ingot | 持有 rod_aluminum ×16 | ingot_aluminum ×4 |
| machine:anode_butt | 残极回炉 | machine:ingot | 持有 anode_butt ×8 | anode_block ×4 |
| machine:alum_calciner | 铝厂：焙烧窑 | machine:alum_precipitator | 放置 alum_calciner_t4 ×1 | alumina ×16 |
| machine:tube | 铝管（可选） | machine:ingot | 持有 tube_aluminum ×8 | 经验 30 |
| machine:plate | 铝板 | machine:ingot | 持有 plate_aluminum ×32 | 经验 30 |
| machine:wire | 铝导线（可选） | machine:ingot | 持有 wire_aluminum ×32 | 经验 30 |
| machine:gear | 铝齿轮 | machine:plate | 持有 gear_aluminum ×16 | plate_aluminum ×4 |
| machine:anode_supply | 阳极常备（可选） | machine:anode_butt | 交付 anode_block ×32 | coke ×16 |
| machine:alum_cell | 铝厂：电解槽 | machine:alum_calciner、machine:ingot | 放置 alum_cell_t4 ×1 | coke ×16 |
| machine:shipment | 整批铝锭 | machine:plate | 交付 ingot_aluminum ×128 | coke ×32 |
| machine:battery | 储能柜 | machine:plate | 放置 battery ×2 | plate_aluminum ×8 |
| machine:alum_caster | 铝厂：铸锭机 | machine:alum_cell | 放置 alum_caster_t4 ×1 | 经验 40 |
| machine:supply | 铝板常供（可选） | machine:shipment | 交付 plate_aluminum ×64 | lye ×8 |
| machine:alum_mill | 铝厂：铝轧机 | machine:alum_caster | 放置 alum_mill_t4 ×1 | ingot_aluminum ×8 |
| machine:alum_press | 铝厂：挤压机（可选） | machine:alum_caster | 放置 alum_press_t4 ×1 | ingot_aluminum ×8 |
| machine:alum_foil | 铝厂：铝箔轧机（可选） | machine:alum_caster | 放置 alum_foil_mill_t4 ×1 | ingot_aluminum ×8 |
| machine:alum_profile | 铝厂：型材挤压机（可选） | machine:alum_caster | 放置 alum_profile_press_t4 ×1 | ingot_aluminum ×8 |
| machine:foil_stock | 第一卷铝箔 | machine:alum_foil | 持有 foil_aluminum ×16 | 经验 40 |
