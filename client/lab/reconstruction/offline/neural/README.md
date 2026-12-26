# 用游戏真实世界训练两倍超分网络

跟踪 #2687。采样用游戏自己的世界生成、材质、昼夜和天气（`client/desktop` 的 `reconstruction` 开关），网络在开发机上离线训练。仓库自带两份运行端权重，采样数据、新检查点和实验权重留在仓库外。

## 生成数据

```sh
cd client
cargo build --locked --profile ci-test -p mw-desktop --features reconstruction
cd lab/reconstruction/offline/neural
# 训练种子 1001–1600，验证种子 9001 起。每个种子约 600 MB、约 1 分钟（软件渲染，4 核）。
MW_BIN=$PWD/../../../../target/ci-test/mw-game sh gen.sh 1001 1090 1 /tmp/data/train
MW_BIN=$PWD/../../../../target/ci-test/mw-game sh gen.sh 9001 9012 1 /tmp/data/val
```

每处随机挑地点、样板（院子、方块陈列、玻璃、机器、灯、水池）、时刻、天气和机位（静止、走动、横移、转头、快速甩头），输出 640×360、输入 320×180，参考每像素 4 样本，连带自研与通用两种结果。训练只把通用结果当“修正”路线的输入，监督只有高采样参考。

八个验收景观只用于评测：按[上级说明](../README.md)导出后用 `pack.py` 压缩。

## 网络与训练

`model.py` 是三层小 U 形网络，递归使用自己上一帧的输出。输出是历史、本帧 3×3 加权滤波、（修正路线的）通用结果三者按子像素加权的凸组合，不会凭空造出纹理。每个输入像素 11748 次乘加，参数 37852 个。

```sh
export OMP_NUM_THREADS=4
python3 -B train.py /tmp/data/train /tmp/correct.pt --route correct --steps 14000
(cd .. && sh build.sh)   # score.py 借用上级的指标实现
python3 -B score.py /tmp/data/vista --model correct=/tmp/correct.pt
python3 -B media.py /tmp/data/vista/lantern-pond-1-walk /tmp/media --model correct=/tmp/correct.pt --crop 0,180,160,120
python3 -B export_weights.py /tmp/correct.pt /tmp/mw-correct-unet-v1.mwnn
```

`--route scratch` 不读通用结果。`--width 8,16,24 --teacher 大网络.pt` 用蒸馏训缩小版（每输入像素 6244 次乘加）。中断后用 `--resume 检查点` 接着训。

## 首次结果（修正路线，2026-12-23）

225 段里取 160 段，14000 步，4 核 CPU 约两个小时。八景静止与走动 16 段平均（不参与训练）：

| 方法 | PSNR ↑（dB） | SSIM ↑ | 时间误差 ↓ | 清晰度误差 ↓ |
| --- | ---: | ---: | ---: | ---: |
| 修正网络 | 35.496 | 0.9333 | 0.00766 | 0.00941 |
| 自研 | 35.112 | 0.9251 | 0.00789 | 0.01029 |
| 通用 | 34.078 | 0.9058 | 0.00802 | 0.01116 |

缩小版（6000 步）在更新后的主干上重导的八景里为 35.451 / 0.9343 / 0.00737，同批大网络 35.651 / 0.9376 / 0.00720，自研 35.222 / 0.9294 / 0.00743。

限制：只在软件渲染、640×360、高档光影、2 倍超分上验证；目标显卡耗时与显存未测；通用算法目前只在 Vulkan 可用，修正路线因此也只能在 Vulkan 上跑。雾河静止仍落后自研约 0.4 dB。

## V2 递归特征神经时域超分（`mw-neural-tsr-v2`）

关联 #4364（父单 #4358），保留 V1（`model.py` / `train.py` / `mw-lab-neural::Correct`）完全兼容。

- **架构**（`model_v2.py` + `sampling_v2.py` + `client/lab/neural/src/v2/`）：
  - 1/2 渲染分辨率轻量门控深度可分离 U 形骨干（standard `(24, 32)` 编码阶段双块多尺度 `dilation=1,2`；lite `(16, 24)` 单块 `dilation=1`）；
  - 递归紧凑 8 通道半精度时域潜在状态（1/2 渲染分辨率，门控更新）；
  - 渲染分辨率逐像素输出头（双线性采样骨干特征 + 本像素历史差/遮挡/反应/运动及可选通用差）；
  - 同时支持 `scratch`（独立无通用超分依赖，跨后端可用）与 `correct` 双模式。
- **4K 低显存 WGSL 推理**：双缓冲 10-10-10-2 RGB 历史、扩张运动 `f16×2` 与对数深度对（`curr|prev` `u16`）、2 个半分辨率特征池（`A0`/`A1`）并在 `enc2` 阶段临时复用空闲 `latent[now]`，消除 33 通道大输入缓冲与读写别名。
- **训练与蒸馏**（`train_v2.py`）：自动适配 CUDA / MPS / CPU，支持混合精度（MPS 统一内存默认 fp32 防溢出并关闭 `non_blocking`）、线性预热 + 余弦学习率、EMA、多帧展开时域反传、复合损失（Charbonnier L1 + 像素风边缘 + 时域一致 + 拉普拉斯高频细节）与 V1/V2 教师到学生知识蒸馏。

```sh
python3 -B train_v2.py /tmp/data/train /tmp/v2_correct_std.pt --route correct --steps 4000
python3 -B train_v2.py /tmp/data/train /tmp/v2_correct_lite.pt --route correct --width 16,24 --lite --teacher /tmp/v2_correct_std.pt --steps 4000
python3 -B train_v2.py /tmp/data/train /tmp/v2_scratch_std.pt --route scratch --steps 4000
python3 -B export_weights.py /tmp/v2_correct_std.pt /tmp/v2_correct_std.mwnn
```

### 用随附权重微调或蒸馏

在本目录运行，训练集与验证集按上文用不同种子采集。只用自有训练场景的高采样参考作真值，八景留给验收。小场景也可用训练集的 `--paired` 导出，验证集用普通导出。分别用 `pack.py` 压缩到不同目录，成功后原始目录会被删除。示例步数与学习率仅作起点。

```sh
base=../../../neural/weights/correct-tsr-v2.mwnn
python3 -B train_v2.py /tmp/data/train /tmp/tuned.pt --route correct --init "$base" --lr 0.0001 --steps 500
python3 -B train_v2.py /tmp/data/train /tmp/lite.pt --route scratch --lite --width 16,24 --teacher /tmp/tuned.pt --steps 4000
python3 -B export_weights.py /tmp/lite.pt /tmp/lite.mwnn
(cd .. && sh build.sh)
python3 -B score.py /tmp/data/val --model base="$base" --model tuned=/tmp/tuned.pt --model lite=/tmp/lite.mwnn
OMP_NUM_THREADS=1 python3 -B -m unittest test_pretrained test_v2
```

- `--init` 只载入同路线、同宽度、同层数的 V2 参数，优先取检查点中的 EMA。优化器、学习率计划和步数从头开始。继续中断的训练用 `--resume` 加完整检查点，两者互斥。
- `--teacher` 与 `score.py --model` 接受本项目 V1/V2 的 `.mwnn` 或可信的 `.pt` 检查点，教师可与学生结构不同。运行端文件不含优化器状态。其他网络的权重需要匹配的模型实现与输入约定。
- 同一网络微调主要改善重建质量。轻量版的帧率收益需在同一显卡、场景与渲染比例下测量，离线评分只比较画质。

### 规模、显存与小规模实训对照

验证平台：macOS Apple M5 Max（Metal，PyTorch 2.6.0 CPU `bfloat16` 训练与 20 步 MPS `fp32` 冒烟）。

- **Python ↔ WGSL 数值对齐**（Metal，`parity_v2.rs`，5 帧）：`correct/std` 最大 MAE `0.000116`、`correct/lite` `0.000115`、`scratch/std` `0.000271`、`scratch/lite` `0.000272`，四档均 **0 像素**超过 `0.02`（阈值 `0.002`）。
- **数据集说明**：本机 Apple M5 Max `AGXMetalG17X` 对 `builtin_high` 线性高档渲染存在既有回退/崩溃问题，导致 `MW_DATASET` 与 `mw-lab-reconstruction` 返回“只支持线性亮度的离屏场景”，且本机无 Linux 软件 Vulkan（`llvmpipe`）。因此下表质量指标在 **12 段训练种子（1001–1012）与 8 段非重叠留出种子（9001–9008）合成像素风硬边运动序列（256×144→512×288，20 帧）**上等步数（300 步）实测；真实引擎 `MW_DATASET` 实训、八景验收与软件 Vulkan 对齐待 Linux/Vulkan 环境复跑上方命令完成。

| 方法 | 参数量 | MACs/输入像素 | `.mwnn` 体积 | 2K 逻辑显存 | 4K 逻辑显存 | PSNR↑（dB） | SSIM↑ | 时间误差↓ | 清晰度误差↓ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `own-synth`（基线） | — | — | — | — | — | 21.623 | 0.6563 | 0.03505 | 0.02776 |
| `gen-synth`（基线） | — | — | — | — | — | 22.882 | 0.7086 | 0.04446 | 0.02854 |
| `v1-correct`（对照） | 37,852 | 11,748 | 152 KB | 285.64 MiB | 642.70 MiB | 23.263 | 0.7174 | 0.04069 | 0.02594 |
| `v2-correct-std` | 15,384 | 4,524 | 62 KB | 91.41 MiB | 205.66 MiB | 23.751 | 0.7432 | 0.03762 | 0.02588 |
| `v2-correct-lite`（蒸馏） | 7,096 | 2,922 | 29 KB | 84.38 MiB | 189.84 MiB | 23.794 | 0.7457 | 0.03740 | 0.02591 |
| `v2-scratch-std` | 14,360 | 3,720 | 58 KB | 63.28 MiB | 142.38 MiB | 22.966 | 0.7039 | 0.04120 | 0.02599 |
| `v2-scratch-lite`（蒸馏） | 6,200 | 2,174 | 25 KB | 56.25 MiB | 126.56 MiB | 22.961 | 0.7037 | 0.04120 | 0.02597 |
