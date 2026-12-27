# 裂解与塑料（machine:chem_plastic）

共 26 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:pl_crack | 石脑油裂解 |  | 机器产出 cracked_gas 4000 毫升 | iron_plate ×8 |
| machine:pl_mild | 浅度裂解 | machine:pl_crack | 机器产出 cracked_gas_mild 4000 毫升 | copper_plate ×8 |
| machine:pl_deep | 深度裂解 | machine:pl_crack | 机器产出 cracked_gas_deep 4000 毫升 | wire ×16 |
| machine:pl_chill | 冷箱降温 | machine:pl_crack | 机器产出 cold_cracked_gas 4000 毫升 | copper_plate ×8 |
| machine:pl_ethylene | 分出乙烯 | machine:pl_chill | 机器产出 ethylene 8000 毫升 | pipe_sealed_t0 ×16 |
| machine:pl_propylene | 分出丙烯 | machine:pl_chill | 机器产出 propylene 6000 毫升 | 玻璃 ×8 |
| machine:pl_pe | 聚合乙烯 | machine:pl_ethylene | 机器产出 polyethylene_melt 4000 毫升 | iron_plate ×8 |
| machine:pl_pp | 聚合丙烯 | machine:pl_propylene | 机器产出 polypropylene_melt 4000 毫升 | copper_plate ×8 |
| machine:pl_pc | 聚碳酸酯 | machine:pl_propylene | 机器产出 polycarbonate_melt 4000 毫升 | 玻璃 ×16 |
| machine:pl_sheet | 绝缘片 | machine:pl_pe | 机器产出 sheet_polyethylene ×32 | wire ×16 |
| machine:pl_tube | 耐蚀管 | machine:pl_pp | 机器产出 tube_polypropylene ×32 | fluid_pipe_t2 ×8 |
| machine:pl_pane | 透明板 | machine:pl_pc | 机器产出 pane_polycarbonate ×24 | iron_plate ×8 |
| machine:pl_ldpe | 低密度牌号 | machine:pl_pe | 机器产出 ldpe_melt 2000 毫升 | iron_plate ×8 |
| machine:pl_hdpe | 高密度牌号 | machine:pl_pe | 机器产出 hdpe_melt 2000 毫升 | copper_plate ×8 |
| machine:pl_sheet_supply | 绝缘片备货 | machine:pl_sheet | 交付 sheet_polyethylene ×64 | circuit ×4 |
| machine:pl_tube_supply | 耐蚀管备货 | machine:pl_tube | 交付 tube_polypropylene ×48 | iron_plate ×16 |
| machine:pl_copolymer | 抗冲共聚 | machine:pl_pp、machine:pl_ethylene | 机器产出 copolymer_melt 2000 毫升 | iron_plate ×8 |
| machine:pl_window | 装观察窗 | machine:pl_pane | 放置 shell_window ×16 | 经验 20 |
| machine:pl_film | 吹膜 | machine:pl_ldpe | 机器产出 film_polyethylene ×32 | pipe_sealed_t0 ×8 |
| machine:pl_pipe | 高密度管材 | machine:pl_hdpe | 机器产出 pipe_polyethylene ×16 | tank_t1 ×2 |
| machine:pl_recycle | 废塑回炉 | machine:pl_sheet、machine:pl_tube | 确认 | wire ×16 |
| machine:pl_shell | 共聚外壳 | machine:pl_copolymer | 机器产出 shell_copolymer ×16 | chest_t2 ×2 |
| machine:pl_seal | 薄膜密封圈 | machine:pl_film | 交付 part_seal_ring ×64 | pipe_t3 ×8 |
| machine:pl_tank | 塑料储罐 | machine:pl_pipe | 机器产出 tank_t2 ×2 | fluid_pipe_t3 ×8 |
| machine:pl_chest | 塑壳箱 | machine:pl_shell | 机器产出 chest_t3 ×4 | iron_plate ×16 |
| machine:pl_battery | 轻壳电池 | machine:pl_shell | 机器产出 suit_battery_t2 ×1 | circuit ×4 |
