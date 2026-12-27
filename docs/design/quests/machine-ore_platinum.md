# 铂族分离（machine:ore_platinum）

共 13 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:pgm_slime | 电解槽底的黑泥 |  | 机器产出 anode_slime ×4 | 铜锭 ×32 |
| machine:pgm_bulk_slime | 阳极泥要攒量 | machine:pgm_slime | 机器产出 anode_slime ×64 | 铜锭 ×64 |
| machine:pgm_strip | 硫酸脱铜 | machine:pgm_slime | 机器产出 slime_residue ×8 | 铜锭 ×32 |
| machine:pgm_silver | 泥里的银 | machine:pgm_strip | 交付 powder_silver ×16 | lye ×8 |
| machine:pgm_palladium | 盐酸沉钯铂 | machine:pgm_strip | 机器产出 powder_palladium ×8 | 铜锭 ×32 |
| machine:pgm_ingot | 第一批铂锭 | machine:pgm_palladium | 机器产出 ingot_platinum ×8 | 煤块 ×32 |
| machine:pgm_distil | 硝酸蒸锇钌 | machine:pgm_palladium | 机器产出 powder_ruthenium ×4 | 铜锭 ×32 |
| machine:pgm_part | 分开铑和铱 | machine:pgm_distil | 机器产出 powder_rhodium ×4 | 铁锭 ×32 |
| machine:pgm_supply | 铂粉长期供货（可选） | machine:pgm_ingot、machine:pgm_part | 交付 powder_platinum ×16 | 经验 60 |
| machine:pgm_engine_line | 铑进发动机线 | machine:pgm_part | 放置 car_engine_line_t4 ×1 | casing_t4 ×2 |
| machine:pgm_wafer_saw | 锇进晶圆切割机 | machine:pgm_part | 放置 wafer_saw_t6 ×1 | wire ×32 |
| machine:pgm_catalyst | 铂催化剂 | machine:pgm_ingot | 机器产出 pt_catalyst ×16 | catalyst ×8 |
| machine:pgm_reform | 石脑油重整 | machine:pgm_catalyst | 机器产出 spent_pt_catalyst ×8 | catalyst ×8 |
