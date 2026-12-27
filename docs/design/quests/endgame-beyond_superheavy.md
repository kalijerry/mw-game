# 超重元素（endgame:beyond_superheavy）

共 39 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| endgame:sh_salt | 重元素盐 | machine:beam_source | 机器产出 heavy_salt ×16 | depleted_uranium ×8 |
| endgame:sh_feed | 高纯靶材锭 | endgame:sh_salt | 机器产出 heavy_feed_pure ×12 | plate_tungsten ×8 |
| endgame:sh_backing | 靶托箔 | endgame:sh_salt | 持有 target_backing ×8 | wire_platinum ×8 |
| endgame:sh_shell | 耐压安瓿壳 | endgame:sh_salt | 持有 ampoule_shell ×16 | tube_titanium ×4 |
| endgame:sh_thin | 溅射薄靶 | endgame:sh_feed、endgame:sh_backing | 机器产出 heavy_target_thin ×4 | 玻璃 ×16 |
| endgame:sh_ions | 轻离子安瓿 | endgame:sh_shell | 机器产出 light_ion_ampoule ×8 | ampoule_shell ×4 |
| endgame:sh_station | 重核靶站 | endgame:sh_thin、endgame:sh_ions | 放置 heavy_target_station ×1 | light_ion_ampoule ×2 |
| endgame:sh_tube | 核素转移管 | endgame:sh_station | 放置 transfer_tube ×4 | plate_titanium ×8 |
| endgame:sh_capsule | 中子源胶囊 | endgame:sh_shell | 机器产出 neutron_capsule ×4 | plate_lead ×8 |
| endgame:sh_cooler | 靶冷却块 | endgame:sh_shot | 放置 target_cooler ×4 | heavy_feed_pure ×3 |
| endgame:sh_shot | 第一次打靶 | endgame:sh_station | hot_line:shot ×1 | heavy_target_thin ×2 |
| endgame:sh_splitter | 快速分离室 | endgame:sh_station | 放置 nuclide_splitter ×1 | plate_platinum ×4 |
| endgame:sh_medium | 中靶 | endgame:sh_cooler | 机器产出 heavy_target_medium ×4 | heavy_feed_pure ×6 |
| endgame:sh_long | 打满七十二秒 | endgame:sh_shot | hot_line:long ×1 | light_ion_ampoule ×4 |
| endgame:sh_spent | 废靶重溶 | endgame:sh_shot | 交付 heavy_target_spent ×8 | heavy_salt ×6 |
| endgame:sh_split | 四秒分离 | endgame:sh_splitter、endgame:sh_tube、endgame:sh_shot | hot_line:split ×1 | ampoule_shell ×8 |
| endgame:sh_fixer | 稳定化装置 | endgame:sh_splitter、endgame:sh_capsule | 放置 nuclide_fixer ×1 | neutron_capsule ×2 |
| endgame:sh_thick | 厚靶 | endgame:sh_medium | 机器产出 heavy_target_thick ×2 | target_backing ×4 |
| endgame:sh_passing | 换成慢一点的 | endgame:sh_split、endgame:sh_long | hot_line:split ×10 | light_ion_ampoule ×4 |
| endgame:sh_fixed | 抢在变完之前 | endgame:sh_split、endgame:sh_fixer | hot_line:fixed ×1 | neutron_capsule ×2 |
| endgame:sh_latch | 冷冻锁存柜 | endgame:sh_split | 放置 nuclide_latch ×1 | plate_platinum ×4 |
| endgame:sh_long_nuclide | 长寿重核 | endgame:sh_split | 交付 long_heavy_nuclide ×4 | plate_titanium ×8 |
| endgame:sh_shards | 核碎片 | endgame:sh_split | 交付 nuclide_shards ×8 | ingot_lead ×16 |
| endgame:sh_thick_shot | 冷却跟得上 | endgame:sh_thick | hot_line:thick ×1 | superheavy_alloy_ingot ×1 |
| endgame:sh_fast_tube | 高速转移管 | endgame:sh_fixed | 放置 transfer_tube_t7 ×4 | transfer_tube ×4 |
| endgame:sh_island | 稳定岛核素 | endgame:sh_fixed | 持有 island_nuclide ×4 | ingot_tungsten ×16 |
| endgame:sh_latched | 攒够再放 | endgame:sh_latch、endgame:sh_fixer | hot_line:latched ×1 | neutron_capsule ×4 |
| endgame:sh_pellets | 副产做芯块 | endgame:sh_long_nuclide | 机器产出 decay_pellet ×32 | plate_lead ×8 |
| endgame:sh_shard_metal | 碎片回收 | endgame:sh_shards | 机器产出 pgm_insoluble ×4 | powder_platinum ×2 |
| endgame:sh_full_line | 厚靶连着稳定化 | endgame:sh_thick_shot、endgame:sh_island、endgame:sh_latched | hot_line:thick ×8；hot_line:fixed ×10 | superheavy_alloy_ingot ×2 |
| endgame:sh_alloy | 超重合金 | endgame:sh_island | 机器产出 superheavy_alloy_ingot ×4 | island_nuclide ×1 |
| endgame:sh_supply | 稳定岛供货 | endgame:sh_full_line | 交付 island_nuclide ×8 | ingot_tungsten ×32；neutron_capsule ×4 |
| endgame:sh_suit | 一块板的内衬 | endgame:sh_plate | 机器产出 suit_shield_t3 ×1 | plate_titanium ×8 |
| endgame:sh_plate | 超重屏蔽板 | endgame:sh_alloy | 机器产出 superheavy_plate ×4 | casing_t6 ×2 |
| endgame:sh_weight | 超重配重块 | endgame:sh_alloy | 机器产出 superheavy_weight ×2 | gear_platinum ×4 |
| endgame:sh_anchor | 省下简并料 | endgame:sh_plate、endgame:anchor_dense | 机器产出 gravity_anchor_t2 ×2 | superheavy_alloy_ingot ×1 |
| endgame:sh_casing | 带屏蔽的机壳 | endgame:sh_plate、endgame:casing_t7 | 交付 superheavy_plate ×2；机器产出 casing_t7 ×16 | stellar_particle ×4 |
| endgame:sh_drive | 配平的驱动件 | endgame:sh_weight、endgame:drive_t7 | 交付 superheavy_weight ×1；机器产出 drive_t7 ×16 | gear_platinum ×8 |
| endgame:sh_footing | 压得住的门座 | endgame:sh_weight、endgame:warp_footing | 机器产出 warp_footing ×2 | plate_rubber ×8 |
