# 果树与林木（farm:orchard）

共 19 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| farm:shears | 剪叶取苗 |  | 持有 橡树苗 或 桦树苗 或 松树苗 ×2 | 堆肥 ×4 |
| farm:plant | 栽下树苗 | farm:shears | 放置 橡树苗 或 桦树苗 或 松树苗 ×4 | 堆肥 ×4 |
| farm:grove | 寻特种树 | farm:plant | 持有 sapling_nut 或 sapling_citrus 或 sapling_maple 或 sapling_fruit ×1 | 堆肥 ×8 |
| farm:nursery | 苗圃 | farm:plant | 放置 nursery_t2 ×1 | 堆肥 ×8 |
| farm:rare_plant | 移栽特种树 | farm:grove | 放置 sapling_nut 或 sapling_citrus 或 sapling_maple 或 sapling_fruit ×4 | 堆肥 ×8 |
| farm:seedlings | 批量育苗 | farm:nursery | 持有 橡树苗 或 桦树苗 或 松树苗 ×16 | 堆肥 ×8 |
| farm:fruit | 树上的果子 | farm:rare_plant | 持有 nut 或 citrus 或 wild_fruit ×8 | 堆肥 ×4 |
| farm:graft | 嫁接刀取苗 | farm:rare_plant | 持有 tool_grafter ×1 | 堆肥 ×4 |
| farm:tap | 装汁嘴 | farm:rare_plant | 放置 sap_tap ×1 | sapling ×2 |
| farm:plantation | 铺开树场 | farm:seedlings | 放置 橡树苗 或 桦树苗 或 松树苗 或 sapling_maple ×24 | 堆肥 ×16 |
| farm:fruit_stock | 果子供货（可选） | farm:fruit | 交付 nut 或 citrus 或 wild_fruit ×24 | 堆肥 ×16 |
| farm:rare_stock | 远方树种 | farm:graft | 持有 sapling_giant 或 sapling_frost 或 sapling_palm ×1 | 堆肥 ×8 |
| farm:syrup | 熬枫糖浆 | farm:tap | 持有 syrup_maple ×4 | 堆肥 ×4 |
| farm:fell | 轮伐 | farm:plantation | 挖掘 原木 或 桦木原木 或 松木原木 ×64 | sapling ×8 |
| farm:syrup_supply | 糖浆供货（可选） | farm:syrup | 交付 syrup_maple ×16 | 堆肥 ×16 |
| farm:sawmill | 锯木台 | farm:fell | 放置 sawmill_t1 ×1 | 原木 ×8 |
| farm:planks | 成批出板（可选） | farm:sawmill | 交付 木板 ×256 | 原木 ×16 |
| farm:pulp | 锯末成浆 | farm:sawmill | 持有 wood_pulp ×8 | 原木 ×8 |
| farm:paper | 晾出纸张 | farm:pulp | 交付 paper ×32 | 原木 ×16 |
