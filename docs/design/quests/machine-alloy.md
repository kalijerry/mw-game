# 单晶叶片（machine:alloy）

共 14 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:alloy_foundry | 备镍开线 |  | 交付 ingot_nickel ×128 | ingot_nickel ×32 |
| machine:alloy_master | 镍基母合金 | machine:alloy_foundry | 持有 nickel_master_alloy ×18 | ingot_tungsten ×4 |
| machine:alloy_wax | 叶片蜡模 | machine:alloy_foundry | 持有 wax_pattern ×8 | resin ×8 |
| machine:alloy_resin | 树脂供料（可选） | machine:alloy_wax | 交付 resin ×64 | alumina ×16；经验 40 |
| machine:alloy_stock | 母合金备料（可选） | machine:alloy_master | 交付 nickel_master_alloy ×72 | ingot_titanium ×16；经验 60 |
| machine:alloy_ingot | 保护气重熔 | machine:alloy_master | 持有 superalloy_ingot ×12 | ingot_nickel ×32 |
| machine:alloy_shell | 陶瓷型壳 | machine:alloy_wax | 持有 ceramic_shell ×8 | alumina ×16 |
| machine:alloy_solidify | 定向凝固 | machine:alloy_ingot、machine:alloy_shell | 持有 cast_blade ×4 | ceramic_shell ×4 |
| machine:alloy_scrap | 浇冒口回炉 | machine:alloy_solidify | 交付 gating_scrap ×24 | superalloy_ingot ×8；经验 60 |
| machine:alloy_coat | 热障涂层 | machine:alloy_solidify | 持有 turbine_blade ×4 | alumina ×16 |
| machine:alloy_casters | 重熔和凝固分开（可选） | machine:alloy_solidify | 交付 cast_blade ×8 | superalloy_ingot ×12 |
| machine:alloy_rotor | 高温合金叶轮 | machine:alloy_coat | 持有 turbine_rotor_superalloy ×1 | turbine_blade ×1 |
| machine:alloy_turbine | 给汽轮机换装 | machine:alloy_rotor | 放置 turbine_controller_t3 ×1 | plate_titanium ×32；经验 100 |
| machine:alloy_spares | 备用叶轮（可选） | machine:alloy_rotor | 交付 turbine_blade ×16 | superalloy_ingot ×16；经验 120 |
