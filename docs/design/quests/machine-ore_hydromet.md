# 浮选药剂与电解（machine:ore_hydromet）

共 12 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:activator | 换一种药剂 |  | 持有 reagent_activator ×16 | powder_sulfur ×16 |
| machine:depressant | 压住不要的 |  | 持有 reagent_depressant ×16 | 石灰岩 ×32 |
| machine:cast_nickel | 镍阳极 |  | 机器产出 anode_nickel ×16 | wire ×16 |
| machine:cast_lead | 铅阳极 |  | 机器产出 anode_lead ×16 | wire ×16 |
| machine:zinc_leach | 酸浸锌焙砂 |  | 持有 leach_residue ×8 | brick ×32 |
| machine:activated_zinc | 铅矿里要锌 | machine:activator | 交付 concentrate_zinc ×32；交付 powder_silver ×4 | ingot_zinc ×16 |
| machine:nickel_split | 镍铜分离 | machine:depressant | 交付 concentrate_copper ×16；交付 powder_cobalt ×4 | ingot_nickel ×16 |
| machine:nickel_slime | 槽底的贵货 | machine:cast_nickel | 交付 anode_slime ×8 | plate_steel ×8 |
| machine:lead_slime | 铅阳极泥 | machine:cast_lead | 持有 lead_slime ×4 | 玻璃 ×16 |
| machine:zinc_winning | 电积锌（可选） | machine:zinc_leach | 交付 ingot_zinc ×64 | plate_steel ×16 |
| machine:lead_precious | 从泥里提金银 | machine:lead_slime | 交付 powder_silver ×16；交付 powder_gold ×8 | ingot_gold ×8 |
| machine:residue_germanium | 渣里提锗 | machine:zinc_leach | 交付 powder_germanium ×4 | discrete_part ×16 |
