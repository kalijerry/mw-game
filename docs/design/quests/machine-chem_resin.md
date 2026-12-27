# 树脂与特种聚合物（machine:chem_resin）

共 37 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:rs_reform | 重整 |  | 机器产出 reformate 4000 毫升 | iron_plate ×8 |
| machine:fl_ore | 萤石矿 |  | 持有 ore_fluorite ×16 | 火把 ×16 |
| machine:rs_benzene | 分出苯 | machine:rs_reform | 机器产出 benzene 4000 毫升 | 玻璃 ×8 |
| machine:rs_xylene | 分出二甲苯 | machine:rs_reform | 机器产出 xylene 3000 毫升 | copper_plate ×8 |
| machine:fl_acid | 氢氟酸 | machine:fl_ore | 机器产出 hydrofluoric_acid 4000 毫升 | 玻璃 ×8 |
| machine:rs_cumene | 异丙苯 | machine:rs_benzene | 机器产出 cumene 4000 毫升 | iron_plate ×8 |
| machine:rs_nitride | 苯硝化 | machine:rs_benzene | 机器产出 aromatic_nitride 2000 毫升 | copper_plate ×8 |
| machine:rs_dianhydride | 二酐 | machine:rs_xylene | 机器产出 dianhydride 2000 毫升 | iron_plate ×8 |
| machine:fl_etch | 湿法刻蚀 | machine:fl_acid | 确认 | wire ×16 |
| machine:fl_gas | 电解出氟 | machine:fl_acid | 机器产出 fluorine 2000 毫升 | wire ×16 |
| machine:rs_peroxide | 过氧化 | machine:rs_cumene | 机器产出 cumene_peroxide 4000 毫升 | wire ×16 |
| machine:rs_diamine | 二胺 | machine:rs_nitride | 机器产出 diamine 2000 毫升 | wire ×16 |
| machine:fl_tfe | 四氟乙烯 | machine:fl_gas | 机器产出 tetrafluoroethylene 2000 毫升 | copper_plate ×8 |
| machine:rs_phenol | 苯酚 | machine:rs_peroxide | 机器产出 phenol 2400 毫升 | 玻璃 ×8 |
| machine:rs_acetone | 丙酮 | machine:rs_peroxide | 机器产出 acetone 1600 毫升 | copper_plate ×8 |
| machine:rs_polyimide | 聚酰亚胺 | machine:rs_diamine、machine:rs_dianhydride | 机器产出 polyimide_solution 4000 毫升 | 玻璃 ×8 |
| machine:fl_ptfe | 聚四氟乙烯 | machine:fl_tfe | 机器产出 ptfe_melt 1000 毫升 | iron_plate ×8 |
| machine:rs_bisphenol | 双酚 | machine:rs_phenol、machine:rs_acetone | 机器产出 bisphenol 3600 毫升 | iron_plate ×8 |
| machine:rs_film | 耐热膜 | machine:rs_polyimide | 机器产出 polyimide_film ×16 | plate_titanium ×4 |
| machine:fl_sheet | 含氟衬板 | machine:fl_ptfe | 机器产出 sheet_ptfe ×16 | 玻璃 ×16 |
| machine:rs_epoxy_liquid | 环氧液 | machine:rs_bisphenol | 机器产出 epoxy_liquid 3000 毫升 | wire ×16 |
| machine:rs_film_supply | 耐热膜备货 | machine:rs_film | 交付 polyimide_film ×32 | plate_titanium ×8 |
| machine:fl_seal | 耐蚀密封圈 | machine:fl_sheet | 交付 part_seal_ring ×96 | pipe_t4 ×8 |
| machine:fl_pipe | 衬里密封管 | machine:fl_sheet | 机器产出 pipe_sealed_t4 ×8 | pipe_t4 ×8 |
| machine:fl_tank | 衬里单液库 | machine:fl_sheet | 机器产出 mass_tank_t2 ×1 | iron_plate ×16 |
| machine:rs_fiber | 拉玻纤 |  | 机器产出 glass_fiber ×64 | 玻璃 ×32 |
| machine:rs_epoxy | 固化树脂 | machine:rs_epoxy_liquid | 机器产出 epoxy_resin ×16 | 玻璃 ×16 |
| machine:rs_liner | 轻质货舱内衬 | machine:rs_polyimide、machine:rs_prepreg | 持有 cargo_liner ×4 | coke ×32 |
| machine:rs_sheet | 玻纤板 | machine:rs_epoxy、machine:rs_fiber | 机器产出 glass_fiber_sheet ×32 | copper_plate ×8 |
| machine:rs_liner_supply | 内衬备货 | machine:rs_liner | 交付 cargo_liner ×16 | cargo_liner ×4 |
| machine:rs_prepreg | 预浸料 | machine:rs_epoxy_liquid、machine:rs_fiber | 机器产出 prepreg_glass ×16 | 玻璃 ×16 |
| machine:rs_heat_epoxy | 耐热环氧 | machine:rs_epoxy、machine:rs_diamine | 机器产出 epoxy_heat_resin ×8 | copper_plate ×8 |
| machine:rs_pcb_supply | 覆铜板备货 | machine:rs_sheet | 交付 pcb_laminate ×64 | ic_g2 ×4 |
| machine:rs_board | 层压 | machine:rs_prepreg | 机器产出 board_composite ×8 | plate_aluminum ×4 |
| machine:rs_heat_board | 耐热层压板 | machine:rs_heat_epoxy、machine:rs_sheet | 机器产出 board_composite_heat ×4 | copper_plate ×16 |
| machine:rs_mass_tank | 复合液库 | machine:rs_board | 机器产出 mass_tank_t3 ×1 | iron_plate ×16 |
| machine:rs_filter | 耐热过滤单元 | machine:rs_heat_board | 机器产出 plant_filter_t2 ×1 | gear_titanium ×2 |
