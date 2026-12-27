# 堆芯材料（machine:info_nuclear_material）

共 17 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:nm_zircon | 重砂里的锆 | machine:core_shell | 持有 zircon_sand ×16 | heavy_sand ×32 |
| machine:nm_borax | 硼砂 | machine:core_shell | 持有 borax ×8 | borax ×4 |
| machine:nm_graphite | 石墨化 | machine:core_shell | 机器产出 nuclear_graphite ×4 | coke ×32 |
| machine:nm_feed | 氯化 | machine:nm_zircon | 机器产出 zirconium_feed 4000 毫升 | coke ×32 |
| machine:nm_carbide | 碳化硼 | machine:nm_borax | 机器产出 boron_carbide ×4 | coke ×16 |
| machine:nm_graphite_block | 石墨慢化 | machine:nm_graphite | 放置 fission_graphite ×1 | fission_heat_sink ×4 |
| machine:nm_extract | 锆铪分离 | machine:nm_feed | 机器产出 zirconium_liquor 2800 毫升 |  |
| machine:nm_boron_control | 碳化硼控制棒 | machine:nm_carbide | 放置 fission_control_boron ×1 | boron_carbide ×4 |
| machine:nm_shield | 含硼屏蔽 | machine:nm_carbide | 放置 fission_shield ×1 | plate_lead ×16 |
| machine:nm_sponge | 海绵锆 | machine:nm_extract | 机器产出 sponge_zirconium ×8 | magnesium ×8 |
| machine:nm_extract_more | 扩级 | machine:nm_extract | 机器产出 hafnium_liquor 400 毫升 | pipe ×16 |
| machine:nm_tube | 包壳管 | machine:nm_sponge | 持有 zircaloy_tube ×16 | ingot_tin ×8 |
| machine:nm_tube_supply | 包壳管备货 | machine:nm_tube | 交付 zircaloy_tube ×16 | zircaloy_tube ×4 |
| machine:nm_rod | 锆包壳燃料棒 | machine:nm_tube | 放置 fission_fuel_rod_zr ×1 | rod_uranium ×8 |
| machine:nm_hafnium | 铪锭 | machine:nm_extract_more | 机器产出 hafnium_ingot ×4 | magnesium ×8 |
| machine:nm_superalloy | 加铪重熔（可选） | machine:nm_hafnium | 机器产出 superalloy_ingot ×6，用hafnium_ingot | nickel_master_alloy ×4 |
| machine:nm_hf_control | 铪控制棒 | machine:nm_hafnium、machine:nm_tube | 放置 fission_control_hafnium ×1 | fission_heat_sink ×4 |
