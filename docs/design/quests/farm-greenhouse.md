# 温室与自动农场（farm:greenhouse）

共 26 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| farm:gh_shell | 立起温室 |  | 放置 greenhouse_t3 ×1 | 堆肥 ×8 |
| farm:gh_compost | 堆肥桶 |  | 放置 composter ×1 | 植物纤维 ×8 |
| farm:frame | 农区边框 |  | 放置 farm_frame ×8 | 堆肥 ×4 |
| farm:pond | 养鱼塘 |  | 放置 fish_pond_t1 ×1 | 堆肥 ×4 |
| farm:trap | 下鱼篓 |  | 放置 fish_trap ×1 | 植物纤维 ×8 |
| farm:gh_fert | 备肥 | farm:gh_compost | 持有 堆肥 ×16 | 小麦种子 ×4 |
| farm:gh_water | 接雨水 | farm:gh_shell | 放置 rain_catcher ×1 | 堆肥 ×4 |
| farm:gh_bank | 存进种子库 | farm:gh_shell | farm:seed_bank ×4 | 堆肥 ×8 |
| farm:gh_growth | 催长模块 | farm:gh_shell | farm:gh_module ×1；持有 greenhouse_module_growth_t3 ×1 | 堆肥 ×8 |
| farm:manager | 农场管理器 | farm:frame | 放置 farm_manager_t2 ×1 | 堆肥 ×8 |
| farm:big_pond | 大鱼塘 | farm:pond | 放置 fish_pond_t3 ×1 | 堆肥 ×8 |
| farm:fish_supply | 鲜鱼供货（可选） | farm:pond、farm:trap | 交付 fish_raw 或 生鱼 ×24 | 堆肥 ×16 |
| farm:gh_breed | 温室杂交 | farm:gh_bank | farm:breed ×1 | 小麦种子 ×4 |
| farm:gh_t4 | 四档温室 | farm:gh_growth | 放置 greenhouse_t4 ×1 | 堆肥 ×16 |
| farm:mod_crop | 作物区模块 | farm:manager | 持有 farm_module_crop_t2 ×1 | 小麦种子 ×8 |
| farm:mod_tree | 林木区模块 | farm:manager | 持有 farm_module_tree_t2 ×1 | sapling ×4 |
| farm:gh_wheat | 温室的收成（可选） | farm:gh_bank、farm:gh_fert | 交付 小麦 ×32 | 堆肥 ×16 |
| farm:oil | 榨植物油（可选） | farm:gh_bank | 交付 produce_peanut 或 produce_sunseed ×32 | 堆肥 ×16 |
| farm:gh_temp | 把温度调对 | farm:gh_shell | farm:shift_temp ×4 | 堆肥 ×8 |
| farm:gh_line | 连着选育 | farm:gh_breed | farm:breed ×8 | 堆肥 ×16 |
| farm:gh_harvest | 采收模块 | farm:gh_t4 | 持有 greenhouse_module_harvest_t4 ×1；farm:gh_module ×1 | 堆肥 ×16 |
| farm:field_big | 大农区 | farm:mod_crop、farm:mod_tree | 放置 farm_frame ×28；放置 farm_manager_t2 ×2 | 堆肥 ×16 |
| farm:gh_humid | 把湿度调对 | farm:gh_temp | farm:shift_humid ×4 | 堆肥 ×8 |
| farm:gh_dose | 给温室施肥 | farm:gh_fert、farm:gh_shell | farm:fertilize ×16 | 堆肥 ×8 |
| farm:gh_irrigate | 给温室浇水 | farm:gh_water | farm:water ×16 | 堆肥 ×8 |
| farm:gh_synth | 定向合成 | farm:gh_line | farm:synth ×1 | 堆肥 ×8 |
