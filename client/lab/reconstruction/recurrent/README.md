# 从头重建：循环小网络（#2687 乙路线）

输入低分颜色、深度、运动、反应遮罩和上一帧自己的输出，预测两倍分辨率画面。不依赖任何现成超分算法。
只读 `../offline/dataset.py` 的样本格式与 `../offline/evaluate.py` 的指标，不改它们。

输出像素只能是当前帧邻近实测样本与重投影历史的加权组合，网络不直接生成颜色。

```sh
python3 -B net.py                                 # 参数量与每输入像素乘加
python3 -B train.py DATA OUT.pt --steps 30000     # DATA 下是 train/场景/种子-机位/
python3 -B score.py DATA_WITH_VALIDATION OUT.pt report.json
```

权重和样本不进仓库。需要 PyTorch 与 NumPy，游戏和服务端不依赖它们。
