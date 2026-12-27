# 焦油与生物质（machine:chem_tar）

共 25 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:tar_vat | 发酵罐 | machine:reactor | 放置 culture_controller_t2 ×1 | sawdust ×8 |
| machine:tar_melter | 化开焦油渣 | machine:reactor | 放置 melter_t2 ×1 | tar_residue ×4 |
| machine:tar_ethanol | 第一罐酒精 | machine:tar_vat | 机器产出 ethanol 4000 毫升 | bran ×8 |
| machine:tar_biogas | 沼气点火 | machine:tar_vat | 机器产出 biogas 8000 毫升 | sawdust ×16 |
| machine:tar_oil_first | 焦油出锅 | machine:tar_melter | 机器产出 tar_oil 4000 毫升 | tar_residue ×4 |
| machine:tar_bran | 攒麸皮 | machine:tar_vat | 持有 bran ×16 | bran ×4 |
| machine:tar_sawdust | 锯末也有用 | machine:tar_vat | 持有 sawdust ×32 | sawdust ×8 |
| machine:tar_straw | 整株切秸秆 | machine:tar_vat | 持有 straw ×16 | straw ×8 |
| machine:tar_stock | 焦油渣备料 | machine:tar_melter | 持有 tar_residue ×8 | tar_residue ×4 |
| machine:tar_ethanol_line | 酒精连续发酵 | machine:tar_ethanol | 机器产出 ethanol 64000 毫升 | straw ×32 |
| machine:tar_biogas_line | 沼气发电站的气 | machine:tar_biogas | 机器产出 biogas 128000 毫升 | pipe ×16 |
| machine:tar_benzene | 焦油里的苯 | machine:tar_fraction、machine:tar_oil_first | 机器产出 benzene 8000 毫升 | iron_tube ×8 |
| machine:tar_phenol | 苯酚分出来 | machine:tar_fraction、machine:tar_oil_first | 机器产出 phenol 4000 毫升 | pipe ×8 |
| machine:tar_naphthalene_oil | 萘油分出来 | machine:tar_fraction、machine:tar_oil_first | 机器产出 naphthalene_oil 4000 毫升 | iron_plate ×8 |
| machine:tar_fraction | 焦油精馏塔 | machine:tar_melter | 放置 tower_controller_t3 ×1 | tar_residue ×8 |
| machine:tar_straw_supply | 秸秆常供 | machine:tar_straw | 交付 straw ×64 | straw ×16 |
| machine:tar_ethylene | 酒精脱水 | machine:tar_ethanol | 机器产出 ethylene 8000 毫升 | iron_tube ×8 |
| machine:tar_benzene_line | 苯的长线 | machine:tar_benzene | 机器产出 benzene 64000 毫升 | tar_residue ×16 |
| machine:tar_phenol_line | 苯酚备足 | machine:tar_phenol | 机器产出 phenol 32000 毫升 | resin ×16 |
| machine:tar_resin | 苯酚合树脂 | machine:tar_fraction、machine:tar_bran | 交付 resin ×128 | resin ×32 |
| machine:tar_naphthalene | 浇出萘 | machine:tar_fraction | 持有 naphthalene ×4 | naphthalene ×2 |
| machine:tar_resin_first | 合成第一批树脂 | machine:tar_phenol、machine:tar_ethylene | 机器产出 resin ×64 | resin ×16 |
| machine:tar_naphthalene_supply | 萘的长线 | machine:tar_naphthalene | 交付 naphthalene ×32 | naphthalene ×8 |
| machine:tar_dianhydride | 萘氧化 | machine:tar_naphthalene | 机器产出 dianhydride 4000 毫升 | naphthalene ×4 |
| machine:tar_solvent_wash | 溶剂洗萘 | machine:tar_naphthalene | 机器产出 waste_solvent 4000 毫升 | naphthalene ×4 |
