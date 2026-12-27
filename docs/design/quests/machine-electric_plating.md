# 电气时代：镀层与氧化（machine:electric_plating）

共 15 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:zinc_salt | 配锌槽盐 |  | 机器产出 zinc_salt ×8 | ingot_zinc ×4 |
| machine:nickel_salt | 配镍槽盐 | machine:zinc_salt | 机器产出 nickel_salt ×8 | ingot_nickel ×4 |
| machine:chrome_salt | 配铬槽盐 | machine:zinc_salt | 机器产出 chrome_salt ×8 | ingot_chromium ×2 |
| machine:electrolyte | 配氧化电解液 | machine:zinc_salt | 机器产出 anodize_electrolyte ×8 | plate_aluminum ×4 |
| machine:galvanized | 镀锌钢板 | machine:zinc_salt、machine:anode_line | 机器产出 galvanized_plate ×32 | plate_steel ×16 |
| machine:nickel_bath | 装镀镍槽 | machine:nickel_salt、machine:anode_line | 放置 nickel_bath ×1 | 玻璃 ×8 |
| machine:chrome_bath | 装镀铬槽 | machine:chrome_salt、machine:anode_line | 放置 chrome_bath ×1 | plate_lead ×4 |
| machine:seal_tank | 氧化线加封孔 | machine:electrolyte、machine:rinse_tank | 放置 seal_tank ×1 | iron_plate ×8 |
| machine:galvanized_crane | 镀锌件上码头 | machine:galvanized | 交付 galvanized_plate ×16 | plate_brass ×8 |
| machine:nickel_plated | 镀镍钢板 | machine:nickel_bath | 机器产出 nickel_plated_plate ×16 | plate_steel ×8 |
| machine:chrome_roll | 镀铬辊 | machine:chrome_bath | 机器产出 chrome_roll ×8 | rod_steel ×8 |
| machine:anodized | 阳极氧化铝板 | machine:seal_tank | 机器产出 anodized_plate ×32 | plate_aluminum ×8 |
| machine:nickel_cell | 耐碱电解槽 | machine:nickel_plated | 放置 electrolyzer_t4 ×1 | cable_t4 ×2 |
| machine:chrome_former | 给成形机换辊 | machine:chrome_roll | 放置 former_t4 ×1 | gear_brass ×8 |
| machine:anodized_plant | 氧化铝件进飞机厂 | machine:anodized | 交付 anodized_plate ×32 | gear_aluminum ×8 |
