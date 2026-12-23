"""把检查点写成运行端能直接读的 npz：按层名存单精度权重，另带一段 JSON 配置。

用法：python3 export_weights.py 检查点.pt 输出.npz
卷积权重按 (输出通道, 输入通道, 高, 宽) 排列，偏置一维。
"""

import json
import sys

import numpy as np
import torch

state = torch.load(sys.argv[1], weights_only=True)
config = {
    "version": 1,
    "route": state["route"],
    "step": state["step"],
    "scale": 2,
    "width": [12, 24, 32],
}
arrays = {k: v.float().numpy() for k, v in state["model"].items()}
np.savez(sys.argv[2], config=json.dumps(config), **arrays)
print(config, sum(a.size for a in arrays.values()))
