# 电气时代：漂洗与电镀废水（machine:electric_effluent）

共 8 个任务。本文件由任务数据生成，不要手改。

| 任务 | 标题 | 前置 | 完成条件 | 奖励 |
| --- | --- | --- | --- | --- |
| machine:double_rinse | 两级逆流漂洗 |  | 放置 rinse_tank ×3 | pipe ×8 |
| machine:triple_rinse | 三级逆流漂洗（可选） | machine:double_rinse | 持有 rinse_tank ×8 | pipe ×8 |
| machine:nickel_water | 含镍废水单独走 | machine:double_rinse | 机器产出 nickel_wastewater 4000 毫升 | lye ×4 |
| machine:chrome_water | 还原含铬废水 | machine:double_rinse | 机器产出 chrome_sludge ×4 | iron_salt ×4 |
| machine:nickel_precipitate | 沉镍 | machine:nickel_water | 机器产出 nickel_sludge ×4 | lye ×8 |
| machine:nickel_recover | 离子回收（可选） | machine:nickel_water | 交付 nickel_salt ×4 | resin ×8 |
| machine:chrome_smelt | 回收铬 | machine:chrome_water | 交付 chrome_sludge ×8 | ingot_chromium ×2 |
| machine:nickel_smelt | 污泥回炉 | machine:nickel_precipitate | 持有 ingot_nickel ×4 | coke ×8 |
