# 决策 0015 · 「暮锻曜仪」界面设计系统、双端渲染管线与向后兼容契约

**状态**　**提案待确认（四项核心方向已拍板）**（关联总览 #3259、本单 #3260；上层基线为[决策 0003](0003-native-client.md)、[决策 0008](0008-browser-entry.md)与[决策 0010](0010-phone-entry.md)）。本单任务书原拟占用 `0014` 编号；因三维矿脉体系决策记录（[决策 0014](0014-vein-system.md)，#3234 / PR #3275）已先期占号合入 `main`，遵循[文档索引](../README.md)“四位编号全仓库唯一、只增不改号”规则，本决策顺延定为 **`0015`**。

本单仅交付架构决策与[「暮锻曜仪」设计系统规范](../design/art/ui-design-system.md)，不修改任何 `.rs` 源码、`Cargo.toml`、着色器、材质包、`tools/` 脚本或 `fixtures/` 数据。

| 类别 | 状态 | 内容摘要 |
| --- | --- | --- |
| 四项核心设计定调（D1–D4） | **已拍板** | 「暮锻曜仪」暗默认 + 浅色「瓷昼」+ 兼容「经典」；标题页高/中画质 3D 巡航 + 低配/手机静态回退；首期 100% 纯 `egui::Primitive::Mesh` 管线（真 GPU 高斯模糊留作后续高画质可选）；`preview.rs` 自动继承暗色、`demo/` 范围外 |
| 色板 Token 与 WCAG 2.1 门禁 | 提案（待维护者确认） | 结构化 Token ID 取代 RGB 精确反查；54 组前景×三主底面及 2 组 `text.on_accent` 全部实测 `≥ 4.5:1`，禁用纯黑 `#000000` 与纯白 `#FFFFFF` |
| 架构与兼容契约 | 提案（待维护者确认） | `mw-ui` 定义 `TextMeasure` 依赖倒置接口；`UiEvent::Tick(dt)` 纯视觉动效；`mw-metal` 补齐 `Nearest`/`Linear` 双采样器；兼容 `gui.json` 7 配色键与 18 元素键；`mw-inspector` 不依赖 `mw-ui`、`mw-desktop` 不引入物理/车队包 |
| 待实机微调参数 | 待实机校准 | 动效时长微调、半透明表面叠层通透度、标题页 3D 巡航机位与低配回退阈值、`PaintCache` 帧耗时预算上限、手机横屏 `Compact` 细节间距（在 S02–S12 逐项实测校准） |

---

## 一、背景与现状根因

仓库已完成 Wave 1/2 界面配色清理与音效底座（#2924–#2929、#2968，`UiSound` 六语义及去重排空）、材质包界面皮肤读包（#2902），以及已合入的聊天框美化与主题配色桥（#3228 / PR #3245，`client/desktop/src/overlay/chat_style.rs`）。但全量界面仍存在四项根因性割裂：

1. **默认外观定位倒挂**：`crates/mw-ui/src/settings/appearance.rs` 中 `Appearance::default()` 为 `UiStyle::Auto` + `pack_modern: false`，在默认包下直接返回浅灰斜面 `Look::Classic`，与局内 HUD 及 `crates/mw-ui/src/theme.rs` 的深青灰+暖铜基准背道而驰，导致玩家进入游戏即面对 HUD 与菜单/背包两套冲突视觉。
2. **四套视觉语言并存**：`mw-ui` 内部 `panel` / `metal` / `pixel` 各自为战、`client/desktop/src/overlay/goal.rs::paint_chip` 硬编码直角条、`overlay/` 散落 3–8px 无统一标准的黑盒、以及多处裸默认 `egui::Window`（`voxel_ui/locks.rs` 容器锁、`voxel_ui/controller.rs` 控制器、`voxel_ui/script.rs` 筛选脚本、断线弹窗与指挥台等）同屏冲突。
3. **缺少可执行设计系统契约**：尚无分层海拔与圆角阶梯、等宽数字（`MonoNumeric`）与字阶规范、动效节奏与无障碍「减弱动态效果」约束，也缺少桌面/手柄/手机（[决策 0010](0010-phone-entry.md)）统一的响应式断点与防撞规约。
4. **双后端与材质包边界未锁定**：
   - `client/metal/src/hud.rs` 在编码时显式跳过非 `Primitive::Mesh` 图元（即忽略 `Primitive::Callback`），且 `client/metal/src/hud/setup.rs` 当前仅创建一个 `Linear` 采样器，未按纹理选项区分 `Nearest`/`Linear`，会导致像素图标与九宫格皮肤在 Metal 后端发糊；
   - `crates/mw-ui/src/skin.rs` 与 `client/uipaint/src/skin/parse.rs` 仍通过 RGB 精确反查做主题换色和 `gui.json` 覆盖，同色值无法区分语义；`DrawList::skin` 未覆盖全部窗口类型，且 `GuiSkin::revision` 当前仅为 `0/1` 二值，存在换包后缓存未刷新的隐患。

因此在动手改动任何界面代码前，由本决策与[「暮锻曜仪」设计系统规范](../design/art/ui-design-system.md)一次性钉死视觉、管线与架构边界，支撑后续 S02–S12（#3261–#3272）12 张子单并行实施。

---

## 二、四项已拍板核心决策与取舍

### D1 · 主风格与三档主题体系（已拍板）

- **结论**：确立自有设计系统 **「暮锻曜仪」**（承接[美术风格指南](../design/art/style-guide.md)「暮色锻造」世界观：深板岩青灰底、暖琥珀铜主强调、左上 45° 统一光源与六大功能色码）。
  - 暗色 **「暮锻」** 成为全局默认外观，纠正 `Appearance::default()` 回落 `Look::Classic` 的倒挂问题；
  - 内置高明度珍珠陶瓷浅色变体 **「瓷昼」**，满足明亮环境与浅色偏好；
  - 保留 **「经典」** 复古斜面作为可选兼容档，不强迫偏好像素复古的玩家迁移。
- **取舍对比**：
  - 备选 1（继续以「经典」作默认）：与世界观、局内 HUD 及聊天面板长期割裂，否决。
  - 备选 2（彻底删除「经典」档）：破坏既有偏好与像素材质包兼容预期，否决。

### D2 · 标题页 3D 实景巡航与静态回退（已拍板）

- **结论**：首次启动与返回标题页时，**高/中画质**启用预设轻量化 3D 实景巡航，取代当前空转纯天空；**低配设备与手机端**自动回退为静态景深氛围图，避免首屏编译与显存峰值拖慢冷启动。
- **取舍对比**：
  - 备选 1（全端静态图）：桌面端首屏沉浸感弱，难以直接展现体素光影质感，否决。
  - 备选 2（全端强制加载完整 3D 世界）：低配机与手机冷启动慢且易超显存预算（违背[决策 0010](0010-phone-entry.md) 低画质起步约束），否决。

### D3 · 首期纯 `egui::Primitive::Mesh` 管线与磨砂预算（已拍板）

- **结论**：首期 100% 采用纯 **`egui::Primitive::Mesh`** 绘制管线，通过 2–6px 微圆角、顶点线性渐变、半透明磨砂板岩底、左上 45° 1px 受光亮边与 90–180ms 轻量缓动达成精密仪器质感。双后端（`mw-graphics` / `mw-metal`）与安卓端**零额外着色器开销**；**真 GPU 背景高斯模糊**留作后续高画质可选增强，不作为首期硬依赖。
- **配套要求**：在 S03（#3262）补齐 `mw-metal` 的 `Nearest` / `Linear` 双采样器支持，确保像素图标与九宫格皮肤贴图锐利、矢量字体平滑。
- **取舍对比**：
  - 备选 1（首期引入多 Pass GPU 高斯模糊或 `Primitive::Callback`）：`mw-metal` 不执行 `Primitive::Callback`，会造成双后端分裂并在安卓带宽受限设备上显著增加帧耗时，否决。

### D4 · 边缘模块范围界定（已拍板）

- **结论**：
  - `client/desktop/src/metal_backend/preview.rs`（以及同模块 `scene.rs` 的开发预览窗）随 S03（#3262）在 `storage::fonts(&ctx)` 同处挂接 `egui` 主题桥，自动继承「暮锻」暗色配色，不为其单独做定制布局重绘；
  - 早期静态演示目录 `demo/`（`demo/shell.html`、`style.css`、`interface.js`）显式列为 **本系列范围外**，不作修改。

---

## 三、双后端、跨端与模块依赖红线

### 3.1 严格遵守 ADR-0003 五条架构原则

| 原则 | 本系列落地约束 |
| --- | --- |
| **P1 核心无图形/窗口/墙钟依赖** | `mw-ui`、`mw-machine-ui`、`mw-hudlayout` 严禁依赖 `egui`、`wgpu`、`mw-metal`、`winit`、`Instant::now` 或 `SystemTime::now`。所有动效仅消费宿主通过 `UiEvent::Tick(dt)` 传入的帧间隔，纯视觉插值且零模拟副作用 |
| **P2 项目自有数据类型** | 颜色与界面语义由 `mw-ui` 自有结构化 Token ID 表达，不暴露 `egui::Color32`、`Visuals` 或图形句柄给核心规则或存档 |
| **P3 图形后端独占 GPU 资源** | `mw-uipaint` 负责将 `DrawList` 转译为 `egui` 图元与纹理句柄；`mw-graphics` 与 `mw-metal` 各自管理纹理上传、裁剪与采样器，设备重建只重建图形资源 |
| **P4 存档/协议/材质包兼容** | 主题切换与界面升级不改变世界存档或联机协议；旧 `Appearance` 配置平滑迁移；旧材质包 `gui.json` 配色键与元素贴图保持向后兼容（见第五节） |
| **P5 双后端可分别替换与回退** | `mw-graphics`（wgpu）与 `mw-metal`（原生 Metal）互不引用，全部界面经标准 `Primitive::Mesh` 输出；启动参数 `--backend=wgpu` / `--backend=metal` 均可独立运行与回退，S12（#3272）对两后端做同屏视觉一致性对照 |

### 3.2 跨端边界（ADR-0008 与 ADR-0010）

- **浏览器入口（[决策 0008](0008-browser-entry.md)）**：只做桌面键鼠，与原生桌面共用 `mw-ui` / `mw-uipaint` 与 `egui::Primitive::Mesh` 管线，零自定义着色器依赖确保 WebGPU / WebGL 2 路径一致。
- **手机入口（[决策 0010](0010-phone-entry.md)）**：安卓横屏复用 `mw-desktop` 同一份界面库，全面遵守三档响应式断点（`Compact` / `Standard` / `Wide`）、触控主控件热区 `≥ 44×44pt`、槽位 `≥ 36×36pt`、不依赖 Hover 暴露核心信息，并在低画质下自动退回静态标题背景。
- **全域防撞**：全部局内 HUD 浮层、状态行、聊天、提示与 Toast 统一接入 `mw-hudlayout::Stage`（`Layer::World(0)` 至 `Layer::Toast(6)`），杜绝浮层互盖。

### 3.3 依赖白名单与单文件规模红线

依据 `CONTRIBUTING.md` 第 3 节与 `tools/{crate,wiring,package}_rules.py`：

1. **`mw-inspector` 严禁新增 `mw-ui` 依赖**：独立引擎调试器保持不依赖玩法与界面规则库，在 S11（#3271）仅通过包内本地常量镜像「暮锻曜仪」色板完成视觉对齐。
2. **`mw-desktop` 严禁新增 `mw-vehicle` / `mw-fleet` 依赖**：S10（#3270）载具驾驶舱 HUD 与车队蓝图装配面板仅消费只读遥测与蓝图快照，不直接调用物理求解器或修改物理规则。
3. **特性门控兼容**：S06（#3265）轻量战斗反馈 HUD 经 `mw-play` 只读快照暴露，确保在关闭 `combat` 特性时同样顺利编译。
4. **单文件硬上限**：所有手写源码严格 `≤ 300` 行、`≤ 24 KiB`（LF）。贴近上限的旧文件（如 `settings/control.rs`、`creative_screen.rs`、`vault_screen.rs`、`form_screen.rs`、`mw-machine-ui/lib.rs` 等）必须在新增功能前先按布局、绘制与事件拆分子模块。

---

## 四、依赖倒置（`TextMeasure`）、主题桥与绘制缓存契约

### 4.1 零图形依赖的 `TextMeasure` 依赖倒置

当前 `mw-ui` 排版只能按字符数粗略估算宽度，CJK 混排、多字重与等宽数字容易截断或溢出。为同时满足精准排版与 ADR-0003 P1 零图形依赖：

- 在 `mw-ui`（S02 / #3261）定义纯 trait `TextMeasure`（输入文本、逻辑字号、字体样式族 `Regular`/`Semibold`/`MonoNumeric`，返回逻辑宽度、行高及按最大宽度折行/省略结果），并提供确定性无头默认实现，供 `mw-ui` 单元测试与无窗口测试零图形环境直接复现。
- 在 `mw-uipaint`（S03 / #3262）实现 `EguiTextMeasure`，在绘制与布局前通过 `egui::Fonts` 注入真实字形度量。

### 4.2 `egui` 主题桥与 `chat_style.rs`（#3228 / PR #3245）协同

- `origin/main` 已合入 #3228（PR #3245），新增 `client/desktop/src/overlay/chat_style.rs`，示范了将 `mw_ui::theme` 颜色桥接为 `egui::Color32`、统一 2px 微圆角与 1px 顶边微高光的做法。
- S03（#3262）在 `mw-uipaint` 建立全局 `egui::Visuals` / 样式桥，由「暮锻 / 瓷昼 / 经典」结构化 Token 统一驱动所有 `egui` 控件（同时使 `metal_backend/preview.rs` 与残留窗口自动收口）。
- S06（#3265）将已合入的聊天面板样式接入同一套 Token 桥以支持暗/浅/经典联动切换，完整保留 PR #3245 已交付的输入框、候选浮层与参数提示交互逻辑。

### 4.3 `PaintCache` 静止态零上传与动效隔离

- 静止帧保护：`client/uipaint/src/cache.rs` 中的 `PaintCache` 通过比对 `DrawCmd`、布局参数、字体探针与 `skin_rev` 实现静止态直接复用已排版 `Shape`。
- 动效隔离规则：微动效（悬停、按压、数值阻尼、Toast 滑入、告警呼吸）仅在状态跃迁或活跃窗口期内更新；到达目标态后立即收敛并停止产出差异命令，恢复零重排、零上传路径。
- 修复 `GuiSkin::revision` 二值问题：改为随实际加载内容单调递增的修订号，避免切换两个不同覆盖包时命中陈旧缓存。

---

## 五、结构化 Token 与 `gui.json` 向后兼容契约

### 5.1 告别 RGB 精确反查

- 现状：`crates/mw-ui/src/skin.rs`（`Look::text`/`fill`/`frame`）与 `client/uipaint/src/skin/parse.rs`（`token_for_color`）按 RGB 三元组匹配替换颜色，一旦两种语义色值接近或新增语义色即发生误映射或漏映射。
- 新契约：S02（#3261）在 `mw-ui` 引入结构化语义 Token ID（表面 6 项、边框 4 项、文字 4 项、强调与六大功能色 7 组及其二阶衍生 `bg`/`border`，详见[设计系统规范](../design/art/ui-design-system.md)第二节）。绘制原语优先携带语义 Token 或已由主题解析后的颜色与 Token 标签，换色与材质包覆盖按 Token ID 精确解析。

### 5.2 材质包 `gui.json` 向后兼容（ADR-0003 P4）

任何已发布或玩家自制的 v1 材质包无需修改即可继续生效，且继续通过 `tools/check_pack.py` 与 `tools/check_ui_env.py` 校验：

1. **7 个标准配色键（及 6 个既有扩展键）兼容**：`assets/packs/default/gui.json` 定义的 7 个配色键（`accent`、`energy`、`good`、`shadow`、`text`、`text_dim`、`warn`）以及 `client/uipaint/src/skin/parse.rs` 已识别的 6 个扩展键（`accent_dim`、`panel`、`panel_light`、`slot`、`slot_hover`、`tip_bg`）继续被 `GuiSkin` 解析并自动投影到对应的新语义 Token（逐项映射表见[设计系统规范](../design/art/ui-design-system.md)第九节）。
2. **全部既定元素键兼容**：任务书中概括称“15 个九宫格元素”；经核查 `assets/packs/default/gui.json` 与 `tools/pack_gui.py`，默认包实际登记 **18 个元素键**（10 个带 `slice` 九宫格切边：`panel`、`panel_inset`、`button`、`button_hover`、`button_pressed`、`button_disabled`、`tab`、`tab_active`、`tooltip`、`bar_bg`；8 个整图拉伸：`slot`、`slot_hover`、`slot_selected`、`crosshair`、`bar_energy`、`bar_progress`、`bar_good`、`bar_warn`）。新绘制管线必须 100% 兼容全部 18 个元素键的贴图覆盖；未覆盖的元素自动回退到「暮锻曜仪」纯 `Mesh` 矢量绘制。
3. **补齐 `GuiSkin` 覆盖链**：S02/S03 修复当前 `DrawList::skin` 未覆盖 `metal`/`pixel`/标题菜单等窗口的断链，确保材质包覆盖在全量界面一致生效。

### 5.3 听觉反馈契约

延续 `crates/mw-ui/src/ui_audio.rs` 与 `ui_sounds.rs` 的既有设计：`UiSound` 保持六类纯数据语义（`Click`、`Back`、`Tab`、`Toggle(bool)`、`Denied`、`Tick`），严格遵循“仅交互事件触发、单次事件去重排空、绘制阶段零发声”。

---

## 六、受影响模块、协作边界与 S02–S12 落地路线

### 6.1 受影响模块与职责边界

| 模块 / 路径 | 角色与改动范围 | 禁止越界项 |
| --- | --- | --- |
| `crates/mw-ui` | 结构化 Token、新绘制原语、动效通道、`TextMeasure` trait、标准控件库、默认外观纠偏 | 零图形/窗口/墙钟依赖 |
| `client/uipaint` | 原语转译为 `egui::Primitive::Mesh`、`EguiTextMeasure`、`egui` 主题桥、`GuiSkin` Token 覆盖与修订号修复 | 不引入玩法规则或 GPU 后端直调 |
| `client/metal` | `HudPass` 补齐 `Nearest`/`Linear` 双采样器，按 `ImageDelta::options` 绑定 | 不依赖 `mw-graphics`/`wgpu`，不要求 `Primitive::Callback` |
| `client/hudlayout` | 全域 HUD 浮层、Toast、仪表与模态框按 `Layer` 0–6 统一 `reserve`/`place` 防撞 | 保持零依赖纯布局包 |
| `crates/mw-machine-ui` | 收敛工业机器/库网工控视图至 `surface.console` 与新标准控件 | 保持规则层边界，不引入图形库 |
| `client/desktop` | 主界面 3D 巡航/静态回退、HUD 收口、背包/附魔/工控/载具/指挥台/领地与太空界面落地、`preview.rs` 继承主题桥 | 不新增 `mw-vehicle`/`mw-fleet` 依赖；不触碰 `demo/` |
| `client/inspector` | 仅本地镜像「暮锻曜仪」色板常量以统一视觉 | **严禁**新增 `mw-ui` 依赖 |
| `web/` 与安卓入口 | 网页控制台视觉对齐、安卓横屏 `Compact` 断点与 `≥ 44pt` 触控收口 | 不拆分独立界面规则或存档格式 |

### 6.2 与已合入基线及在途 Issue 的协作边界

- **已合入基线**：Wave 1/2 配色与 `UiSound`（#2924–#2929、#2968）、材质包皮肤读包（#2902）、聊天输入框/候选浮层/参数提示美化（#3228，已由 PR #3245 合入 `main`，核心样式位于 `client/desktop/src/overlay/chat_style.rs`）。S03/S06 直接承接其成果，不破坏已有补全与提示交互。

| 在途 Issue | 归属主题 | 本系列硬边界 |
| --- | --- | --- |
| `#3212` / `#2178` | 载具物理 HUD 遥测 / 方块物理载具 | S10 仅消费只读遥测与蓝图视图，不改物理规则，不向 `mw-desktop` 引入物理/车队包 |
| `#2739` | 铭刻附魔系统 | S07 仅消费既有 `mw-enchant` 与 `client/play/src/actions/enchant.rs` 只读预览与执行接口，不改附魔数值规则 |
| `#1531` | 巨型工厂 | S09 厂房分层蓝图与缺料清单专题页与之对齐接口，不覆写工厂仿真逻辑 |
| `#2037` / `#2038` | 安卓手机入口（ADR-0010） | 全系列遵守横屏 `Compact` 断点与 `≥ 44pt` 热区，S11 统一触控收口 |

### 6.3 后续 S02–S12 落地路线

| 阶段 | 子单 | 核心交付 | 前置依赖 |
| --- | --- | --- | --- |
| 第 0 阶段 | **S01（#3260）** | 本决策（ADR-0015）与[「暮锻曜仪」设计系统规范](../design/art/ui-design-system.md) | 无 |
| 第 1 阶段（底座） | **S02（#3261）** | `mw-ui` 扩展圆角/渐变/矢量原语、结构化 Token、`TextMeasure`、`UiEvent::Tick`、纠偏默认外观、补齐 `GuiSkin` 覆盖链 | S01 |
| 第 1 阶段（底座） | **S03（#3262）** | `mw-uipaint` 纯 `Mesh` 转译、多字重/等宽测宽、`egui` 主题桥（含 `preview.rs` 继承）、`mw-metal` 双采样器 | S02 |
| 第 1 阶段（底座） | **S04（#3263）** | `mw-ui` 标准控件库（按钮/页签分段/Toggle/滑块/模糊选择器/液柱槽/箭流/矢量仪表/富文本提示/Toast/模态框/键帽） | S02 |
| 第 2 阶段（核心界面） | **S05（#3264）** | 主界面 3D 巡航与静态回退、世界卡片、联机/试玩/加载与分组设置改键、手柄焦点闭环 | S03、S04 |
| 第 2 阶段（核心界面） | **S06（#3265）** | 局内 HUD 全域 `Stage` 防撞、体征/大小地图/死亡/联机与轻量战斗反馈统一样式、去裸 `egui::Window` | S03、S04 |
| 第 2 阶段（通用玩法） | **S07（#3266）** | 背包/创造/配方/径向轮盘/提示卡重构，补齐五类饮食营养平衡面板、容器锁去裸化与三页签铭刻附魔界面 | S03、S04 |
| 第 3 阶段（工业专业） | **S08a（#3267）** | 通用机器/储罐/砂床铸造/物流管线工控升级，控制器与筛选脚本去裸化 | S03、S04 |
| 第 3 阶段（工业专业） | **S08b（#3268）** | 库网六件套工控视觉统一与生产流程图升级 | S03、S04 |
| 第 3 阶段（工业专业） | **S09（#3269）** | 拆解过载 `SiteScreen` 为核电能源、厂房蓝图、农牧蜂场、谐质研究与村民交易五大专题界面 | S03、S04 |
| 第 3 阶段（载具与工程） | **S10（#3270）** | 模块化载具四模驾驶舱平视 HUD、车队蓝图装配面板与俯视指挥台工程工具坞 | S03、S04 |
| 第 4 阶段（太空与跨端） | **S11（#3271）** | 领地大地图层、轨道大环/熔星炉/太空漫步平视标尺、`web/` 与 `mw-inspector` 色板对齐、安卓横屏触控收口 | S06、S10 |
| 第 5 阶段（全局终验） | **S12（#3272）** | 暗色「暮锻」/浅色「瓷昼」/经典档全界面视觉回归矩阵、WCAG 对比度、双后端一致性与 `PaintCache` 性能预算终验 | S05–S11 |

### 6.4 回退与验收门槛

- **主题级回退**：玩家可在设置中随时切换回「经典」复古斜面档；材质包覆盖随时可通过叠层移除回退至内置「暮锻曜仪」。
- **后端级回退**：任意后端回归时可通过启动参数在 `--backend=wgpu` 与 `--backend=metal` 间重启回退，不影响存档与模拟。
- **合并门槛**：全系列所有子单均须通过 `python3 -B tools/check_names.py`、`python3 -B tools/check_structure.py`、`python3 -B tools/check_doc_links.py`、`python3 -B tools/check_i18n.py`、`python3 -B tools/check_ui_env.py`（涉及资产/文案时）及受影响工作区的格式化、静态分析与单元测试；最终在 S12（#3272）以可复现的截图矩阵与帧耗时实测闭环。

---

[「暮锻曜仪」设计系统规范](../design/art/ui-design-system.md) · [美术风格指南](../design/art/style-guide.md) · [决策 0003 原生客户端](0003-native-client.md) · [决策 0010 手机入口](0010-phone-entry.md)
