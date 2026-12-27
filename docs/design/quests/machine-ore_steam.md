# 蒸汽选矿（machine:ore_steam）

共 13 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:steam_jig | 跳汰机 |  | 放置 jig_t3 ×1 | 齿轮 ×8 |
| machine:steam_hammer | 蒸汽锤 |  | 放置 steam_hammer_t3 ×1 | 齿轮 ×8 |
| machine:steam_jig_lead | 铅里带银 | machine:steam_jig | 持有 powder_silver ×8 | 煤块 ×32 |
| machine:steam_jig_copper | 铜里带金 | machine:steam_jig | 持有 powder_gold ×8 | 经验 40 |
| machine:steam_roaster | 焙烧炉 | machine:steam_jig | 放置 roaster_t3 ×1 | iron_plate ×16 |
| machine:steam_feed | 跳汰机供料 | machine:steam_jig | 交付 sized_zinc 或 sized_lead ×128 | tailings ×32 |
| machine:hammer_sized | 锤碎铅锌 | machine:steam_hammer | 机器产出 sized_zinc ×6 | 煤块 ×16 |
| machine:hammer_plate | 机器锻板 | machine:steam_hammer | 机器产出 iron_plate ×8 | 铁锭 ×8 |
| machine:steam_calcine | 焙砂 | machine:steam_roaster | 持有 roasted_copper 或 roasted_lead 或 roasted_zinc 或 roasted_nickel ×32 | 煤块 ×32 |
| machine:steam_sulfur | 硫收下来 | machine:steam_roaster | 交付 powder_sulfur ×64 | 木炭 ×16 |
| machine:hammer_rod | 锻钢杆 | machine:hammer_plate | 机器产出 rod_steel ×8 | ingot_steel ×4 |
| machine:steam_lead | 焙出来的铅 | machine:steam_calcine | 交付 ingot_lead ×64 | 经验 60 |
| machine:hammer_supply | 锻板供货（可选） | machine:hammer_rod、machine:hammer_sized | 交付 iron_plate ×64；交付 copper_plate ×64 | 齿轮 ×16 |
