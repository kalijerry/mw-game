# 超限件与路线（machine:haul_route）

共 11 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:haul_yard | 超限件发运场 |  | 放置 haul_yard ×1 | iron_plate ×16 |
| machine:haul_pad | 就位座 | machine:haul_yard | 放置 haul_pad ×1 | 岩石 ×32 |
| machine:haul_flatbed | 公路平板车 | machine:haul_yard | 持有 haul_flatbed ×1 | 木板 ×32 |
| machine:haul_road | 一条宽路 | machine:haul_pad | 放置 haul_road ×64 | 砾石 ×64 |
| machine:haul_first | 第一组主变压器 | machine:haul_road、machine:haul_flatbed | haul:delivered/transformer ×1 | iron_plate ×32 |
| machine:haul_buoys | 标出航道 | machine:haul_first | 放置 haul_buoy ×32 | 木板 ×32 |
| machine:haul_deck | 钢桥面 | machine:haul_first | 放置 haul_deck ×16 | plate_steel ×4 |
| machine:haul_heavy_bed | 重型液压车 | machine:haul_first | 持有 haul_flatbed_heavy ×1 | pipe ×16 |
| machine:haul_barge | 甲板驳船 | machine:haul_buoys | 持有 haul_barge ×1 | iron_plate ×16 |
| machine:haul_by_road | 常走的大件路 | machine:haul_first | haul:road ×8 | 砾石 ×64 |
| machine:haul_by_water | 走水路 | machine:haul_barge | haul:water ×1 | plate_steel ×8 |
