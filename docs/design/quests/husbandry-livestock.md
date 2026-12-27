# 牲畜与产物（husbandry:livestock）

共 23 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| husbandry:fiber_feed | 拌饲料 |  | 合成 饲料 ×4 | 植物纤维 ×8 |
| husbandry:trough | 放饲槽 |  | 放置 饲槽 ×1 | 饲料 ×8 |
| husbandry:fence | 围畜栏 | husbandry:trough | 放置 畜栏围栏 ×12 | 饲料 ×4 |
| husbandry:dry_grass | 晒干草 | husbandry:fiber_feed | 放置 drying_rack ×1 | 植物纤维 ×8 |
| husbandry:stock_feed | 存足饲料 | husbandry:fiber_feed、husbandry:fence | 持有 饲料 ×32 | 植物纤维 ×8 |
| husbandry:milk | 第一桶奶 | husbandry:fence | 持有 牛奶 ×2 | 饲料 ×8 |
| husbandry:egg | 捡蛋 | husbandry:fence | 持有 鸡蛋 ×4 | 饲料 ×4 |
| husbandry:fleece | 剪绒 | husbandry:fence | 持有 绒毛 ×2 | 饲料 ×8 |
| husbandry:meat | 出栏 | husbandry:fence | 持有 raw_meat ×4 | 饲料 ×8 |
| husbandry:herd_milk | 奶品供货（可选） | husbandry:milk、husbandry:stock_feed | 交付 牛奶 ×16 | 饲料 ×16 |
| husbandry:herd_egg | 鲜蛋供货（可选） | husbandry:egg、husbandry:stock_feed | 交付 鸡蛋 ×24 | 饲料 ×16 |
| husbandry:herd_fleece | 绒毛供货（可选） | husbandry:fleece、husbandry:stock_feed | 交付 绒毛 ×16 | 饲料 ×16 |
| husbandry:cooked_egg | 煎蛋 | husbandry:egg | 持有 cooked_egg ×4 | 饲料 ×4 |
| husbandry:spinner | 纺车 | husbandry:fleece | 放置 spinner ×1 | 绒毛 ×2 |
| husbandry:roast | 烤肉备粮（可选） | husbandry:meat | 交付 烤肉 ×16 | 饲料 ×16 |
| husbandry:feed_mix | 配合饲料 | husbandry:stock_feed | 持有 feed_mix ×16 | 植物纤维 ×8 |
| husbandry:feeder | 饲料机 | husbandry:stock_feed | 放置 feeder_t1 ×1 | feed_mix ×8 |
| husbandry:loom | 织机 | husbandry:spinner | 放置 loom ×1 | yarn ×6 |
| husbandry:collector | 产物收集器 | husbandry:herd_milk、husbandry:herd_egg | 放置 collector_t1 ×1 | feed_mix ×8 |
| husbandry:breed_first | 配上第一对 | husbandry:stock_feed | husbandry:bred ×1 | 饲料 ×8 |
| husbandry:cloth_run | 布匹供货（可选） | husbandry:loom、husbandry:herd_fleece | 交付 cloth ×16 | 饲料 ×16 |
| husbandry:breed_pedigree | 养出良种 | husbandry:breed_first、husbandry:feed_mix | husbandry:bred ×8 | feed_mix ×8 |
| husbandry:collect_run | 一趟趟收成（可选） | husbandry:milk | husbandry:collect ×32 | feed_mix ×4 |
