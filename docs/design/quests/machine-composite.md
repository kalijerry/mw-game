# 复合材料（machine:composite）

共 16 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:comp_hall | 开复合材料厂 |  | 放置 plant_terminal_composite ×1 | plate_titanium ×8 |
| machine:comp_prepreg | 做预浸料 | machine:comp_hall | 持有 prepreg ×16 | epoxy_resin ×8 |
| machine:comp_uni | 单向铺层 | machine:comp_prepreg | 放置 comp_layup_uni_t6 ×1 | polyimide_film ×4 |
| machine:comp_quasi | 多向铺层 | machine:comp_prepreg | 放置 comp_layup_quasi_t6 ×1 | polyimide_film ×4 |
| machine:comp_clave_beam | 长件热压罐 | machine:comp_uni | 放置 comp_autoclave_beam_t6 ×1 | plate_aluminum ×16 |
| machine:comp_clave_mixed | 混装热压罐 | machine:comp_uni、machine:comp_quasi | 放置 comp_autoclave_mixed_t6 ×1 | prepreg ×8 |
| machine:comp_clave_panel | 板件热压罐 | machine:comp_quasi | 放置 comp_autoclave_panel_t6 ×1 | plate_aluminum ×16 |
| machine:comp_ndt_beam | 探伤出梁 | machine:comp_clave_beam | 持有 composite_beam ×16 | prepreg ×8 |
| machine:comp_ndt_panel | 探伤出板 | machine:comp_clave_panel | 持有 composite_panel ×16 | prepreg ×8 |
| machine:comp_repair | 修补缺陷件 | machine:comp_ndt_panel | 放置 comp_repair_t6 ×1 | epoxy_resin ×4 |
| machine:comp_chop | 边角料磨短纤 | machine:comp_ndt_panel | 放置 comp_chopper_t6 ×1 | epoxy_resin ×4 |
| machine:comp_blade | 胶接桨叶 | machine:comp_ndt_beam | 放置 comp_blade_bond_t6 ×1 | composite_beam ×2 |
| machine:comp_wing | 胶接机翼 | machine:comp_ndt_beam、machine:comp_ndt_panel | 放置 comp_wing_bond_t6 ×1 | composite_panel ×2 |
| machine:comp_board_fill | 短纤基材 | machine:comp_chop | 持有 glass_fiber_sheet ×8 | epoxy_resin ×4 |
| machine:comp_tank | 胶接贮箱 | machine:comp_wing | 持有 rocket_tank ×2 | composite_panel ×4 |
| machine:comp_supply | 交付结构件 | machine:comp_ndt_beam、machine:comp_ndt_panel | 交付 composite_panel ×64 | carbon_tow ×32 |
