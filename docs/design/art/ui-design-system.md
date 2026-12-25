# 「暮锻曜仪」界面设计系统规范

**状态**　第一版，作为全量界面升级（总览 #3259、S02–S12 / #3261–#3272）的唯一可执行视觉与交互规格；核心架构边界与四项已拍板定调见[决策 0015](../../decisions/0015-ui-design-system.md)，体素材质与世界观基准见[美术风格指南](style-guide.md)。

> **确认与微调界定**：本文中的**四项核心定调**（暗色「暮锻」默认+浅色「瓷昼」+兼容「经典」、标题页高/中画质 3D 巡航+低配/手机静态回退、首期纯 `egui::Primitive::Mesh` 管线、`preview.rs` 继承与 `demo/` 范围外）及 **WCAG 2.1 ≥ 4.5:1 对比度门禁**为锁定基线；文内标注为“待实机微调”的动效毫秒数、透明度百分比与紧凑断点间距可在 S02–S12 实机验证后微调，但不得破坏对比度门禁与架构红线。

---

## 一、设计语言定位与三档主题

「暮锻曜仪」直接承接「暮色锻造」的美术语言：**冷色板岩的沉静底面、暖色琥珀铜的精密强调、统一的左上 45° 受光高光，以及严格表意而不作纯装饰的功能色码**。所有窗口、浮层与工控仪器像同一座工坊出品的精密仪表：克制、对齐、层次清晰、读数一眼可辨。

### 1.1 五条核心界面原则

1. **同源光照**：所有界面元素共享左上 45° 光源。凸起面左上亮、右下暗；内凹槽左上暗、右下微亮，与体素世界贴图保持一致。
2. **颜色只表意**：中性板岩与珍珠陶瓷承载 85% 以上面积；暖铜只用于主行动点与焦点；六大功能色仅传达对应领域语义，不做无意义彩边装饰。
3. **五域分层不打架**：从主菜单的浸润通透，到 HUD 的轻盈克制，再到工台的温润与工控的精密，按场景控制透明度、信息密度与边框权重，彻底消除 `mw-ui` / `paint_chip` / 散装黑盒 / 裸 `egui::Window` 的视觉割裂。
4. **数值优先可读**：一切动态读数使用等宽数字（`MonoNumeric`）右对齐或定宽排版，避免刷新抖动；关键告警同时结合颜色、图标与文字，不单靠色相区分。
5. **双端无障碍同源**：全量绘制 100% 走 `egui::Primitive::Mesh`，保证 `mw-graphics`、`mw-metal` 与安卓端一致呈现；完整支持键鼠、手柄焦点导航、触屏热区与「减弱动态效果」。

### 1.2 三档主题定位

| 主题档 | 定位 | 底面基调 | 默认状态 | 说明 |
| --- | --- | --- | --- | --- |
| **暮锻（暗色）** | **全局默认** | 深板岩青灰（`#172027`）+ 暖琥珀铜（`#E48B3C`） | 首次启动默认 | 纠正旧版 `Appearance::default()` 回落 `Look::Classic` 的倒挂问题，与局内 HUD 和世界氛围无缝统一 |
| **瓷昼（浅色）** | 内置浅色变体 | 高明度珍珠陶瓷（`#E8E5DE`）+ 锻铜褐（`#9A4D10`） | 设置可随时切换或跟随系统浅色 | 面向强环境光与浅色偏好玩家，同样严格通过全套 WCAG ≥ 4.5:1 对比度门禁 |
| **经典（兼容）** | 复古斜面兼容档 | 浅灰立体斜面（沿用既有 `Look::Classic` 语义） | 设置可选或由声明 `classic` 的旧包沿用 | 保护老玩家与像素风格材质包偏好；所有新控件在经典档下也提供清晰可读的回退样式 |
| **玻璃（实验）** | 可切换的实验档 | 深蓝半透明面板、大圆角、天蓝强调，`Look::Glass`；圆角换算集中在 `mw-ui/src/draw/glass.rs` | 只在设置里手动选，不改默认 | 手动选用，方便和旧外观对照 |

---

## 二、结构化色板令牌表与 WCAG 2.1 核验

以结构化语义 **Token ID** 全面取代 `crates/mw-ui/src/skin.rs` 与 `client/uipaint/src/skin/parse.rs` 的 RGB 精确反查。**硬红线**：全系统禁用纯黑 `#000000` 与纯白 `#FFFFFF`；全部前景文字/图标墨水色在 `surface.base`、`surface.console`、`surface.elevated` 三层主底面上必须满足 **WCAG 2.1 ≥ 4.5:1**，非文字焦点框与图形边界满足 **≥ 3.0:1**。

### 2.1 核心语义色板令牌表

| 令牌分组 | Token ID | 暗色默认「暮锻」 | 浅色变体「瓷昼」 | 用途说明 |
| --- | --- | --- | --- | --- |
| **表面 Surface** | `bg.scrim` | `rgba(10,15,20,0.58)` | `rgba(20,24,28,0.38)` | 模态弹窗与全屏暂停/死亡压暗遮罩 |
| | `surface.hud` | `rgba(20,28,34,0.74)` | `rgba(242,240,234,0.84)` | HUD 轻盈胶囊、小地图框、聊天与浮层背板 |
| | `surface.base` | `#172027` | `#E8E5DE` | 主窗口面板底（背包、建造、配方、设置菜单） |
| | `surface.console` | `#1C232A` | `#E2DFD7` | 工业、机器、库网与工程坞工控底（冷钢向） |
| | `surface.elevated` | `#232F39` | `#F4F2EC` | 浮起卡片、Tooltip、弹窗、次级按钮、悬停项 |
| | `surface.recessed` | `#10171D` | `#D7D3C9` | 内凹槽位、文本输入框、进度条与液柱槽底 |
| **边框 Border** | `border.subtle` | `#26333D` | `#CFCBC0` | 内部分隔发丝线、表格行分隔、弱分组框 |
| | `border.default` | `#0E1418` | `#B5B0A4` | 外框基准描边、右下背光边 |
| | `border.highlight` | `rgba(116,144,164,0.35)` | `rgba(255,255,255,0.75)` | 左上 45° 1px 受光高光边（半透明叠加，非纯白前景） |
| | `border.focus` | `#E48B3C` | `#9A4D10` | 键盘聚焦态、手柄焦点环、选中槽位与激活标线 |
| **文字 Text** | `text.primary` | `#ECE7DC` | `#1D242B` | 标题、正文、关键读数、激活项文字 |
| | `text.secondary` | `#94A3AD` | `#535E67` | 副标、单位、说明文字、未选中页签 |
| | `text.disabled` | `#5B6973` | `#989E9F` | 禁用控件、空槽占位提示（不承担必读正文） |
| | `text.on_accent` | `#172027` | `#F4F2EC` | 暖铜实底主按钮与实心徽章上的反色文字 |
| **品牌强调 Accent** | `accent.primary` | `#E48B3C` | `#9A4D10` | 主 CTA、选中高亮、当前步骤与活跃光标 |
| | `accent.dim` | `#8C5120` | `#E5C4A6` | 主强调次级底色、按下/选中浅衬底、范围选区 |
| **六大功能色 Functional** | `func.power` | `#E8B93C` | `#7D5A00` | 电力：发电、储能、电网负荷、线缆与功耗 |
| | `func.logistics` | `#5AC278` | `#1B6B36` | 物流与正向：物品管线、分拣、正常运行、目标达成 |
| | `func.fluid` | `#4AA3E8` | `#175C99` | 流体与生命维生：流体管、液柱槽、氧气、冷却液 |
| | `func.process` | `#35D2E0` | `#0A6873` | 加工与科研：机器箭流、研究进度、扫描探测 |
| | `func.vault` | `#AC90F2` | `#5D3DB3` | 库网与谐质：存储通道、存储盘、谐质魔能、附魔 |
| | `func.danger` | `#F06A6A` | `#B02424` | 告警与危险：过载、停摆、失速、进水、危险操作 |

### 2.2 六大功能色与品牌强调色的二阶衍生规范

除主前景色（`*.fg`，即上表主值）外，品牌强调与六大功能色统一派生两档辅助令牌：

- **`*.bg`（语义浅底）**：取主色 RGB 叠加 **`16%` 不透明度**（`alpha = 41`），用于语义标签芯片、状态提示条、Toast 轻衬底与图表填充区域；
- **`*.border`（语义描边）**：取主色 RGB 叠加 **`55%` 不透明度**（`alpha = 140`），用于语义提示框边框、聚焦副描边与流程图节点外框；
- **克制约束**：同一面板内同时高饱和出现的功能色原则上不超过 **2 种**（主领域功能色 + 电力/告警状态），避免五彩斑斓削弱可读性。

### 2.3 全量 54 + 2 组 WCAG 2.1 对比度实测核验表

以下全部数值由本节附录的 Python 核验脚本按 W3C WCAG 2.1 相对亮度公式精确算出（在 `0.03928` 与 `0.04045` 两种 sRGB 线性化阈值下结果完全一致，全部 56 组均 `≥ 4.50:1`）。

#### 暗色默认「暮锻」（27 组主底面 + `text.on_accent` + `surface.recessed` 参考）

| 前景 Token | 色值 | vs `surface.base` (`#172027`) | vs `surface.console` (`#1C232A`) | vs `surface.elevated` (`#232F39`) | 核验结果 | 参考 vs `surface.recessed` (`#10171D`) |
| --- | --- | ---: | ---: | ---: | :---: | ---: |
| `text.primary` | `#ECE7DC` | **13.39** | **12.87** | **11.08** | 通过 (AAA) | 14.65 |
| `text.secondary` | `#94A3AD` | **6.37** | **6.12** | **5.27** | 通过 (AA) | 6.97 |
| `accent.primary` | `#E48B3C` | **6.33** | **6.09** | **5.24** | 通过 (AA) | 6.93 |
| `func.power` | `#E8B93C` | **8.99** | **8.64** | **7.44** | 通过 (AAA) | 9.84 |
| `func.logistics` | `#5AC278` | **7.41** | **7.12** | **6.13** | 通过 (AA+) | 8.11 |
| `func.fluid` | `#4AA3E8` | **6.05** | **5.82** | **5.01** | 通过 (AA) | 6.62 |
| `func.process` | `#35D2E0` | **9.00** | **8.65** | **7.45** | 通过 (AAA) | 9.85 |
| `func.vault` | `#AC90F2` | **6.31** | **6.07** | **5.22** | 通过 (AA) | 6.90 |
| `func.danger` | `#F06A6A` | **5.48** | **5.27** | **4.54** | 通过 (AA) | 6.00 |
| `text.on_accent` | `#172027` | — | — | — | **6.33**（vs `#E48B3C`，通过） | — |

#### 浅色变体「瓷昼」（27 组主底面 + `text.on_accent` + `surface.recessed` 使用约束）

| 前景 Token | 色值 | vs `surface.base` (`#E8E5DE`) | vs `surface.console` (`#E2DFD7`) | vs `surface.elevated` (`#F4F2EC`) | 核验结果 | 参考 vs `surface.recessed` (`#D7D3C9`) |
| --- | --- | ---: | ---: | ---: | :---: | ---: |
| `text.primary` | `#1D242B` | **12.46** | **11.77** | **14.00** | 通过 (AAA) | 10.49 |
| `text.secondary` | `#535E67` | **5.27** | **4.98** | **5.93** | 通过 (AA) | 4.44* |
| `accent.primary` | `#9A4D10` | **4.85** | **4.58** | **5.45** | 通过 (AA) | 4.08* |
| `func.power` | `#7D5A00` | **5.01** | **4.73** | **5.63** | 通过 (AA) | 4.21* |
| `func.logistics` | `#1B6B36` | **5.21** | **4.92** | **5.86** | 通过 (AA) | 4.39* |
| `func.fluid` | `#175C99` | **5.51** | **5.21** | **6.20** | 通过 (AA) | 4.64 |
| `func.process` | `#0A6873` | **5.15** | **4.87** | **5.79** | 通过 (AA) | 4.34* |
| `func.vault` | `#5D3DB3` | **6.00** | **5.66** | **6.74** | 通过 (AA) | 5.05 |
| `func.danger` | `#B02424` | **5.34** | **5.05** | **6.00** | 通过 (AA) | 4.50 |
| `text.on_accent` | `#F4F2EC` | — | — | — | **5.45**（vs `#9A4D10`，通过） | — |

> **内凹槽与非文字图形对比度规则**：
> 1. 浅色变体下带 `*` 项在 `surface.recessed`（`#D7D3C9`）上为 `4.08–4.44:1`（满足非文字图形 `≥ 3.0:1`，但低于正文 `4.5:1`）。因此**硬性约定**：在 `surface.recessed` 内部（输入框输入文本、槽位角标、液柱内部读数）正文必须使用 **`text.primary`**（浅色 `10.49:1` / 暗色 `14.65:1`）；语义文字标签一律置于 `surface.base` / `surface.console` / `surface.elevated` 之上。
> 2. 焦点环 `border.focus` 在三层主底面上实测为暗色 `5.24–6.33`、浅色 `4.58–5.45`，远高于非文字界面组件 `3.0:1` 门禁。
> 3. `text.disabled`（暗色 `#5B6973`、浅色 `#989E9F`）按 WCAG 2.1 对非活跃控件的豁免仅用于禁用按钮与空槽弱占位，不得用于承载操作指引、报错或关键读数。

#### 附录：可复现 WCAG 2.1 对比度核验脚本

```python
def rel_lum(hex_str: str) -> float:
    h = hex_str.lstrip("#")
    ch = [int(h[i : i + 2], 16) / 255.0 for i in (0, 2, 4)]
    lin = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in ch]
    return 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]

def contrast(a: str, b: str) -> float:
    la, lb = rel_lum(a), rel_lum(b)
    return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)

THEMES = {
    "dark": (
        {"base": "#172027", "console": "#1C232A", "elevated": "#232F39"},
        {"text.primary": "#ECE7DC", "text.secondary": "#94A3AD", "accent": "#E48B3C",
         "power": "#E8B93C", "logistics": "#5AC278", "fluid": "#4AA3E8",
         "process": "#35D2E0", "vault": "#AC90F2", "danger": "#F06A6A"},
        ("#172027", "#E48B3C"),
    ),
    "light": (
        {"base": "#E8E5DE", "console": "#E2DFD7", "elevated": "#F4F2EC"},
        {"text.primary": "#1D242B", "text.secondary": "#535E67", "accent": "#9A4D10",
         "power": "#7D5A00", "logistics": "#1B6B36", "fluid": "#175C99",
         "process": "#0A6873", "vault": "#5D3DB3", "danger": "#B02424"},
        ("#F4F2EC", "#9A4D10"),
    ),
}
for name, (surfaces, fgs, on_accent) in THEMES.items():
    for fn, fc in fgs.items():
        for sn, sc in surfaces.items():
            cr = contrast(fc, sc)
            assert cr >= 4.5, f"{name} {fn}/{sn} = {cr:.2f}"
    assert contrast(*on_accent) >= 4.5
print("All 56 pairs passed WCAG 2.1 >= 4.5:1")
```

---

## 三、五级海拔、五级圆角与左上 45° 光照模型

### 3.1 五级海拔（Elevation E0–E4）

所有海拔层次均通过纯 `egui::Primitive::Mesh` 填充、顶点渐变、1px 内描边与轻量外扩低透明投影环表达，零额外片元着色器。

| 海拔级别 | 名称 | 典型载体 | 底面 Token | 边框与光照规则 |
| --- | --- | --- | --- | --- |
| **E0** | 内凹层（Recessed） | 物品槽、输入框、进度槽底、液柱槽底 | `surface.recessed` | 上/左 1px 暗线（`border.default`）、下/右 1px 微亮线（`border.subtle`），无外投影 |
| **E1** | 主面板层（Base） | 背包、工台、机器、库网、设置主窗口 | `surface.base` / `surface.console` | 外圈 1px `border.default` + 上/左内侧 1px `border.highlight` + 纵向极淡 3%–5% 顶亮底暗顶点渐变 |
| **E2** | 浮起控件层（Elevated） | 次级按钮、卡片、列表选中项、子分组块 | `surface.elevated` | 外圈 1px `border.subtle` + 上沿 1px `border.highlight`；悬停提亮 1 档，按下下沉 1px |
| **E3** | 浮层与胶囊层（Floating） | HUD 胶囊、小地图框、聊天框、Tooltip、右键菜单 | `surface.hud` / `surface.elevated` | 外圈 1px `border.default`（焦点态切 `border.focus`）+ 上沿 1px `border.highlight` + 2–4px 轻量软投影（`rgba(10,15,20,0.28)`，待实机微调） |
| **E4** | 模态与告警层（Modal） | 暂停菜单、死亡遮罩、危险确认框、语义 Toast | `surface.elevated` + 全屏 `bg.scrim` | 模态框配全屏 `bg.scrim` 压暗，外框 1px `border.default` + 上沿高光；Toast 左侧追加 3px 功能色竖条 |

### 3.2 五级圆角阶梯（Radius R0–R4）

| 圆角级别 | 半径（逻辑 px） | 适用载体 |
| --- | ---: | --- |
| **`R0`** | `0` | 像素分割线、密集数据表单元格、贴边全屏遮罩、`Look::Classic` 复古斜面 |
| **`R1`** | `2` | 物品槽、紧凑标签芯片、聊天面板与候选高亮条（与现有 `chat_style.rs` 的 `PANEL_RADIUS = 2.0` 对齐） |
| **`R2`** | `4` | 标准按钮、输入框、进度条与液柱槽、页签、分段器、常规卡片 |
| **`R3`** | `6` | 主面板窗口、Tooltip、模态确认框、语义 Toast、HUD 信息卡片 |
| **`R4`** | `999` | 全圆角胶囊（HUD 状态丸、徽章）、Toggle 滑轨、状态指示灯、径向轮盘外环 |

### 3.3 统一 45° 左上光源

- **凸起面（E1–E4）**：顶边与左边内侧 1px 绘制 `border.highlight`（避开圆角内缩区），底边与右边保持 `border.default`，顶到底允许 `3%–6%` 极淡顶点线性渐变。
- **内凹面（E0）**：光源反转——顶边与左边暗、底边与右边微亮，使槽位和输入区天然呈现“嵌在面板里”的触感。
- **按下态**：文字与图标向下偏移 `1px`，隐藏上沿 `border.highlight` 并略微加深底面。

---

## 四、字体样式族、7 级字阶与等宽数字规范

### 4.1 三字体样式族

| 样式族 | 适用场景 | 字体来源与回退约定 |
| --- | --- | --- |
| **`Regular`** | 正文描述、物品说明、聊天正文、帮助提示、表格普通列 | 主界面矢量字体（`assets/packs/` 字体或系统 CJK+拉丁回退链） |
| **`Semibold`** | 窗口标题、分组标题、按钮文字、激活页签、告警摘要、键帽标识 | 中粗字重（无独立字重文件时由 S03 合成字重配置或清晰加粗回退，不模糊双影） |
| **`MonoNumeric`** | 所有动态变化的数字、坐标、遥测与配额读数 | 等宽数字或表格数字字体族，确保数字 `0–9` 宽度严格一致、右对齐不抖动 |

### 4.2 `MonoNumeric` 强制适用范围

以下读数一律强制采用 `MonoNumeric`（带单位时数字与单位间留窄空隙 `2–3px`，单位用 `text.secondary`）：

- 性能与网络：FPS、帧耗时（`ms`）、延迟（`ms`）、内存/显存占用、基准成绩；
- 空间与时间：三维坐标（`X / Y / Z`）、区块坐标、时间/昼夜刻、计时器；
- 载具与太空：速度、高度、迎角、稳心高 `GM`、航向角、姿态倾角、氧气/推进剂余量；
- 工业与生存：电量/功率/储能、流体流量与液位、温度/压力、物品堆叠角标、配方耗时与订单完成率/ETA。

### 4.3 7 级字阶表（逻辑 pt）

| 字阶名 | 逻辑字号 | 推荐行高 | 默认样式族 | 典型用途 |
| --- | ---: | ---: | --- | --- |
| **`Display`** | `32–40` | `1.15×` | `Semibold` | 主界面标题徽标、死亡/通关大标题、加载页主标 |
| **`H1`** | `20` | `1.25×` | `Semibold` | 全屏菜单页头、世界管理页头、专题弹窗主标 |
| **`H2`** | `15` | `1.30×` | `Semibold` | 主窗口标题栏、设置大分组头、聊天消息基准（对齐 `chat_style.rs`） |
| **`Title`** | `13.5` | `1.35×` | `Semibold` | 子卡片标题、侧栏导航、按钮正文、输入框与提示卡标题 |
| **`Body`** | `12.5` | `1.40×` | `Regular` | 常规正文、配方/属性行、表单标签、列表条目 |
| **`Caption`** | `11` | `1.35×` | `Regular` / `MonoNumeric` | 单位标注、副说明、键帽副提示、表格次级列、Toast 时间 |
| **`Micro`** | `10` | `1.25×` | `MonoNumeric` / `Semibold` | 物品槽堆叠角标、极紧凑坐标标尺、小地图比例尺（严禁用于长句正文） |

### 4.4 `TextMeasure` 排版与截断规则

- 布局测宽统一经 `mw-ui::TextMeasure` 完成，禁用按字节数或固定字符宽硬猜。
- 窄容器优先保住数值与状态标签；长名称单行截断补 `…`，并在选中或悬停时通过 Tooltip 展示全称。

---

## 五、五大界面域视觉层次规则

| 界面域 | 视觉层次定位 | 主底面 Token | 透明度与边框权重 | 圆角基准 | 信息密度与核心规则 |
| --- | --- | --- | --- | --- | --- |
| **① 主界面与全局菜单** | 画幅浸润层（Atmospheric Glass） | `surface.hud` / `surface.base` | 高通透磨砂板岩 + 1px 受光边，弱化外框避免压迫 3D 巡航画面 | `R2`–`R3` | 低密度、高呼吸感；高/中画质 3D 巡航，低配/手机静态景深图；唯一主 CTA（暖铜实底）；完整手柄焦点闭环 |
| **② 局内 HUD 与交互浮层** | 轻盈透视层（Weightless Telemetry） | `surface.hud` | 高通透、细描边；非关键元素闲置自动淡出净化中心视野 | `R1`–`R4` | 零裸 `egui::Window`、退役硬编码 `paint_chip`；全浮层入 `mw-hudlayout::Stage` 防重叠；聊天沿用并升级 `chat_style.rs` 桥 |
| **③ 背包/建造/配方/生存** | 温润工台层（Tactile Workbench） | `surface.base` + `surface.recessed` | 实底稳重、层次清晰，突出物品图标与槽位触感 | `R1`（槽）/ `R3`（窗） | 中密度；36pt 基准槽位 + 3pt 槽距；装备侧栏/营养平衡/外置创造栏/统一配方卡/扇形径向轮盘/三页签附魔；容器锁去裸化 |
| **④ 机器/工业/库网/蓝图** | 精密工控层（Precision Console） | `surface.console` + `surface.recessed` | 冷钢板岩底 + 清晰分割线 + 严格六大功能色码 | `R1`–`R2` | 高密度但对齐克制；收敛 `panel`/`metal`/`pixel`/裸 `egui`；液柱槽、工艺箭流、模糊物品选择器、库网流程图与 `SiteScreen` 五大专题拆分 |
| **⑤ 载具/指挥台/太空/跨端** | 舱内平视与工程坞层（Cockpit & Orbital） | `surface.hud`（舱内）/ `surface.console`（工程坞） | 舱内极低遮挡矢量细线 + `MonoNumeric`；工程坞与地图可停靠折叠 | `R1`–`R3` | 陆/船/飞艇/飞机四模平视矢量 HUD、车队蓝图装配、俯视指挥台工具坞、领地地图层、轨道/太空标尺、`web/` 与 `mw-inspector` 色板对齐、安卓横屏触控 |

---

## 六、标准控件库规格（S04 蓝图）

S04（#3263）在 `mw-ui` 落地以下 12 类标准控件，供后续 S05–S11 全部界面直接复用，禁止在业务界面手绘散装控件。

1. **按钮（4 变体 × 5 态）**：
   - 变体：`Primary`（`accent.primary` 实底 + `text.on_accent`）、`Secondary`（`surface.elevated` + `border.subtle`）、`Ghost`（透明底，悬停现 `surface.elevated`）、`Danger`（`func.danger.bg` + `func.danger.border` + `func.danger` 文字，或高危确认实底）；
   - 五态：`Default` / `Hover`（90ms 提亮）/ `Pressed`（60ms 下沉 1px、去亮边）/ `Focus`（2px `border.focus` 焦点环）/ `Disabled`（`text.disabled`、点击触发 `UiSound::Denied`）；
   - 高度：桌面标准 `30–34pt`，主菜单主按钮 `38–42pt`，触控模式不低于 `44pt`。
2. **页签、侧栏导航与分段器（Tabs & Segmented Control）**：
   - 水平页签用 `R2` 顶圆角 + 底部 2px `accent.primary` 激活指示条；侧栏导航用左侧 3px 激活条 + `surface.elevated` 衬底；分段器用于 2–4 互斥选项（内凹 `surface.recessed` 轨道 + 浮起 `surface.elevated` 滑块）。切换触发 `UiSound::Tab`。
3. **Toggle 开关与勾选框**：
   - Toggle 采用 `R4` 胶囊轨（宽 `36pt` × 高 `20pt`，触控命中区扩至 `44×44pt`），关态 `surface.recessed` + `border.subtle`，开态 `accent.primary` + 实心滑钮；切换触发 `UiSound::Toggle(on)`。
4. **刻度滑块（Slider）**：
   - 槽高 `6pt`（`R4`），已选段填 `accent.primary`，滑钮直径 `14pt`（聚焦环 `border.focus`），右侧固定 `MonoNumeric` 数值框；步进跨越刻度时触发 `UiSound::Tick`。
5. **输入框与模糊物品选择器**：
   - 内凹 `surface.recessed` + `R2` + 1px `border.default`，聚焦切 `border.focus`；浅色模式下正文强制 `text.primary`；模糊选择器支持键名/译名子串匹配、高亮命中片段、键盘上下与手柄方向键选择。
6. **物品槽与流体液柱槽**：
   - 物品槽标准 `36×36pt`（`R1`，`E0` 内凹），悬停描 `border.highlight`，选中描 2px `border.focus`；右下角 `Micro` `MonoNumeric` 堆叠角标带轻量暗背板防撞图；底部预留 3px 耐久/电量细条。
   - 液柱槽为纵向 `E0` 内凹柱，左侧或右侧带等距 25%/50%/75% 刻度线，填充使用流体语义色或液态贴图 + 顶面 1px 高光液面线，悬停/选中展示精确 `mB` / 上限读数。
7. **工艺箭流进度条与状态条**：
   - 进度条高 `8–12pt`（`R2` 内凹槽），按领域使用六大功能色填充（电力琥珀、加工晶青、物流翠绿、流体蔚蓝、库网幽紫、告警绯红）；机器配方区用箭头轮廓内填 `func.process` 渐进箭流表达加工进度，附 `MonoNumeric` 百分比或剩余时间。
8. **矢量仪表（圆弧、人工地平线、实时折线）**：
   - 全部用纯 `Primitive::Mesh` 线段/多边形构建，供载具驾驶舱、核电/电网负荷与性能诊断复用；底盘刻度用 `border.subtle`，告警区段用 `func.danger`，中心读数强制 `MonoNumeric`。
9. **富文本提示卡（Tooltip）**：
   - 海拔 `E3`（`R3`），结构固定为：标题（`Title` + 品质/功能色）→ 类别副标（`Caption`）→ 属性键值表（右列 `MonoNumeric`）→ 底部键帽操作提示；自动防出屏翻转，触屏/手柄模式改为选中项固定摘要区或按按钮展开。
10. **多条堆叠语义 Toast**：
    - 归属 `Layer::Toast(6)`，右上或底部安全区垂直堆叠，同时最多显示 `3–4` 条，同类消息去重合并并递增计数角标；左侧 3px 功能色竖条 + 图标 + 单/双行摘要。
11. **模态确认框（Modal）**：
    - 归属 `Layer::Modal(5)`，全屏 `bg.scrim` 拦截输入；按钮区遵循“取消在左、主操作在右”，高危操作使用 `Danger` 变体且默认焦点落在安全取消项；支持 `Esc` / 手柄返回键关闭（触发 `UiSound::Back`）。
12. **键帽与手柄图示**：
    - 键盘键帽用 `R1` 浮起小框（`surface.elevated` + 底部 2px 立体底边 + `Caption` `Semibold`）；手柄提示按设备映射为圆形/肩键矢量徽章，随最近输入设备（键鼠 / 手柄 / 触屏）自动切换。

---

## 七、微动效、听觉反馈与无障碍规范

### 7.1 `UiEvent::Tick(dt)` 纯视觉驱动边界

- `mw-ui` 通过 `UiEvent::Tick(dt)`（`dt` 建议由宿主钳制在 `≤ 0.1s`，避免切后台恢复跳变）推进微动效状态机。
- **严禁副作用**：`Tick` 只允许更新透明度、偏移、高亮权重与数值平滑显示，严禁修改游戏库存、触发 `UiAction` 业务命令或改变模拟时间。
- **缓存收敛**：全部活跃插值误差小于阈值（如 `1e-3`）时即刻贴合目标值并清零活跃标记，使 `PaintCache` 立即回到静止态零上传路径。

### 7.2 动效时长与缓动阶梯（待实机微调）

| 动效类型 | 建议时长 | 缓动曲线 | 典型用途 |
| --- | ---: | --- | --- |
| **按压反馈** | `60 ms` | 线性 / 快速减速 | 按钮按下下沉、槽位点击回弹 |
| **悬停过渡** | `90 ms` | Ease-Out | 按钮/列表/槽位悬停底色与亮边浮现 |
| **面板进退** | `140 ms` | Ease-Out（进）/ Ease-In（退） | 窗口打开、菜单页切换、遮罩渐显（微位移 `≤ 6px`） |
| **数值阻尼** | `180 ms` | 指数阻尼 | 血条/电力/液位平滑追随、仪表指针过渡 |
| **Toast 生命周期** | 滑入 `160 ms` + 滞留 `3.5 s` + 淡出 `220 ms` | Ease-Out / Ease-In | 系统通知、解锁提示、联机状态提醒 |
| **告警呼吸** | `1.2 s` 周期 | 正弦平滑（透明度 `0.45–1.0`） | 低血量、失速、过载、进水等高危态外框提示 |

### 7.3 无障碍「减弱动态效果」（Reduced Motion）

在外观设置中提供持久化的 **「减弱动态效果」** 开关：
- 开启后，按压/悬停/面板进退/数值阻尼/Toast 位移均降级为 `0 ms` 即时切换（或 `≤ 80 ms` 纯透明度变化、零位移缩放）；
- 告警呼吸停止周期闪烁，改为静态高对比 `func.danger` 实线外框 + 明确图标与文字提示；
- 标题页 3D 巡航自动切换为静态景深氛围图。

### 7.4 听觉反馈矩阵（`UiSound`）

延续 `crates/mw-ui/src/ui_audio.rs` 与 `ui_sounds.rs` 约定：**仅交互事件触发、单次事件去重排空、绘制阶段零发声**。

| `UiSound` 语义 | 触发场景 |
| --- | --- |
| `Click` | 主确认按钮、打开面板、保存、应用筛选/配方/订单 |
| `Back` | 关闭面板、`Esc`/手柄返回、取消模态框、退回标题页 |
| `Tab` | 切换页签、分段器、侧栏专题与创造分类 |
| `Toggle(bool)` | Toggle 开关与勾选框开/关（区分上下音高） |
| `Denied` | 点击禁用控件、容器锁定、缺料/权限不足 |
| `Tick` | 滑块跨刻度、数量步进微调、径向轮盘切扇区 |

---

## 八、三端响应式布局、触控热区与 `mw-hudlayout::Stage` 防撞约定

### 8.1 三档响应式断点（逻辑像素 pt，待实机微调）

| 断点档 | 判定条件 | 典型设备 | 布局策略 |
| --- | --- | --- | --- |
| **`Compact`** | 逻辑宽 `< 720 pt` **或** 逻辑高 `< 420 pt` | 安卓横屏手机（ADR-0010）、极窄桌面窗口 | 单列优先；常驻侧栏折叠为顶部/边缘抽屉；HUD 次级信息合并进折叠胶囊；模态框贴边留 `8–12pt` 安全边距 |
| **`Standard`** | 逻辑宽 `720..=1280 pt` 且高 `≥ 420 pt` | 主流笔记本、桌面默认窗（`1280×800`）、掌机 | 双栏工台布局（主面板 + 可折叠右侧配方/查询栏）；标准 `10pt` 内边距与 `12pt` 栏间距 |
| **`Wide`** | 逻辑宽 `> 1280 pt` 且高 `≥ 420 pt` | 桌面高分宽屏、超宽屏 | 主面板居中限宽（避免目光跨屏扫描疲劳，如正文窗宽 `≤ 960pt`、工控总览窗宽 `≤ 1180pt`），两侧允许并行停靠蓝图/订单详情 |

### 8.2 触控与手柄硬红线

1. **热区底线**：触控模式下所有主操作按钮、开关、关闭钮与虚拟按键命中热区 **`≥ 44×44 pt`**；物品槽视觉尺寸 **`≥ 36×36 pt`**（槽间留 `3–4 pt`，窄屏下允许命中区外扩或单击选中后弹出快捷动作条）。
2. **安全区**：安卓横屏尊重屏幕圆角与挖孔安全区，关键 HUD 与虚拟摇杆距屏幕边缘预留安全内缩。
3. **禁止仅靠 Hover 暴露核心信息**：触屏与手柄没有自由悬停。任何在键鼠上靠 Hover 显示的重要属性或操作说明，必须在点击选中态或固定摘要栏中同样可读。
4. **手柄焦点闭环**：每个面板与全屏菜单明确声明焦点环路径，当前焦点一律绘制 2px `border.focus` 环，切换子页时自动落焦至首项，无死胡同。

### 8.3 `mw-hudlayout::Stage` 全域防撞约定

依据 `client/hudlayout/src/lib.rs` 的层级定义，所有局内浮层与界面按固定登记顺序入 `Stage`，先登记固定锚点（`reserve`），后请求可避让区域（`place`）：

| `Layer` 值 | 层级名 | 拦截输入 | 典型元素与登记策略 |
| ---: | --- | :---: | --- |
| `0` | `World` | 否 | 准星、方块指向提示、世界内 3D 标记（先 `reserve` 中心准星区） |
| `1` | `Hud` | 否 | 快捷栏、生命/饥饿/氧气条、小地图、载具舱内主仪表（**优先 `reserve`** 固定停靠位） |
| `2` | `Info` | 否 | 目标指引、右上状态仪表、FPS/坐标调试行、轻量战斗反馈（使用 **`place`** 自动避让 `Hud`） |
| `3` | `Chat` | 否（激活输入时由聚焦接管） | 聊天消息区、输入框、候选与参数提示浮层（使用 `place` 避让左下快捷栏/体征条） |
| `4` | `Panel` | **是** | 背包、创造、机器、库网、地图、配方、指挥台工程坞 |
| `5` | `Modal` | **是** | 暂停菜单、死亡界面、断线重连弹窗、高危确认框 |
| `6` | `Toast` | 否 | 多条堆叠语义 Toast（永远置顶，永不被面板或弹窗遮挡） |

---

## 九、旧 `Look` / `theme.rs` 与材质包 `gui.json` 映射迁移表

### 9.1 `Appearance` 与旧 `Look` 迁移规则

| 旧字段 / 状态 | 现行行为 | 「暮锻曜仪」新映射规则 |
| --- | --- | --- |
| `Appearance::default()`（`UiStyle::Auto`, `UiBrightness::System`, `pack_modern: false`） | 误落回 `Look::Classic`（倒挂） | 默认包下解析为暗色 **「暮锻」**；仅当材质包显式声明 `ui_theme: "classic"` 且用户未手动覆盖，或用户主动选择 `Classic` 时启用复古斜面 |
| `UiStyle::Modern` + `UiBrightness::Dark`（或默认暗色） | `Look::Dark` | 映射到 **「暮锻」**（暗色默认） |
| `UiStyle::Modern` + `UiBrightness::Light`（或系统浅色） | `Look::Light` | 映射到 **「瓷昼」**（浅色变体） |
| `UiStyle::Classic` | `Look::Classic` | 保留 **「经典」** 复古斜面兼容档，并接入新控件回退样式 |
| `UiStyle::Glass` | `Look::Glass` | **「玻璃（实验）」**：固定深色，明暗选项锁定；不会被材质包或「自动」选中 |
| `Look::Raw` | HUD/准星/提示框不换色 | 逐步改为直接引用结构化 Token（如 `surface.hud`、`text.primary`），使 HUD 亦能平滑响应「暮锻」/「瓷昼」切换 |

### 9.2 旧 `crates/mw-ui/src/theme.rs` 常量到新 Token 迁移表

| 旧常量（`theme.rs`） | 旧色值 | 迁移目标 Token ID | 备注 |
| --- | --- | --- | --- |
| `PANEL` | `#1D2830` | `surface.base` | 工台主面板底 |
| `STEEL` | `#2A2C33` | `surface.console` | 收敛为冷钢工控底 |
| `PANEL_LIGHT` / `STEEL_LIGHT` | `#34454F` / `#4D505B` | `border.subtle` / `border.highlight` | 按描边 vs 高光分拆 |
| `PANEL_EDGE` / `STEEL_DARK` | `#0E1418` / `#121317` | `border.default` | 统一外框暗描边 |
| `SLOT` / `WELL` | `#121B21` / `#1B1A22` | `surface.recessed` | 统一内凹槽底 |
| `SLOT_HOVER` / `WELL_HOVER` | `#2A3B46` / `#2C2A38` | `surface.elevated` | 悬停浮起态 |
| `TIP_BG` | `rgba(20,28,34,0.95)` | `surface.elevated` / `surface.hud` | 提示卡走 E3，聊天走 `surface.hud` |
| `SCRIM` | `rgba(0,0,0,0.55)` | `bg.scrim` | 告别纯黑 RGB，改用冷板岩深遮罩 |
| `TEXT` / `TEXT_DIM` | `#E9E4D8` / `#8D9AA2` | `text.primary` / `text.secondary` | 全面满足 WCAG ≥ 4.5:1 |
| `ACCENT` / `ACCENT_DIM` | `#E0883A` / `#8F5524` | `accent.primary` / `accent.dim` | 暖琥珀铜校准对比度 |
| `ENERGY` / `GOOD` / `WARN` / `CYAN` | `#E8C43A` / `#6CBF7A` / `#D9534F` / `#35D8E8` | `func.power` / `func.logistics` / `func.danger` / `func.process` | 补齐 `func.fluid` 与 `func.vault` 组成六大功能色 |
| `PLATE` / `PLATE_EDGE` / `PLATE_TEXT` | 黄铜铭牌三色 | `accent.dim` / `accent.primary` / `text.primary` | 纳入统一工控铭牌语义 |

### 9.3 材质包 `gui.json` 配色键向后兼容映射表

继续通过 `tools/check_ui_env.py` 校验，旧材质包无需改键名即可生效：

| `gui.json` 配色键 | 分类 | 覆盖目标 Token |
| --- | --- | --- |
| `accent` | 7 个标准键之一 | `accent.primary`、`border.focus` |
| `energy` | 7 个标准键之一 | `func.power` |
| `good` | 7 个标准键之一 | `func.logistics` |
| `shadow` | 7 个标准键之一 | `border.default` |
| `text` | 7 个标准键之一 | `text.primary` |
| `text_dim` | 7 个标准键之一 | `text.secondary` |
| `warn` | 7 个标准键之一 | `func.danger` |
| `accent_dim` | 既有扩展键 | `accent.dim` |
| `panel` | 既有扩展键 | `surface.base`、`surface.console` |
| `panel_light` | 既有扩展键 | `border.subtle` |
| `slot` | 既有扩展键 | `surface.recessed` |
| `slot_hover` | 既有扩展键 | `surface.elevated` |
| `tip_bg` | 既有扩展键 | Tooltip `E3` 底面 |

### 9.4 材质包 `gui.json` 元素键兼容映射表（实库全部 18 项）

> 注：任务书概括表述为“15 个九宫格元素”；经核查 `assets/packs/default/gui.json` 与 `tools/pack_gui.py`，仓库默认包实际登记 **18 个元素键**（10 个带 `slice` 九宫格切边 + 8 个整图拉伸）。S02/S03 必须完整兼容全部 18 项，未覆盖项平滑回退至「暮锻曜仪」纯 `Mesh` 绘制。

| `gui.json` 元素键 | 拉伸方式（默认包） | 对应「暮锻曜仪」控件 / 区域 |
| --- | --- | --- |
| `panel` | 九宫格（`[4,4,4,4]`） | E1 主窗口与工控窗口外框 |
| `panel_inset` | 九宫格（`[3,3,3,3]`） | E0 内凹子面板与分组底框 |
| `button` / `button_hover` / `button_pressed` / `button_disabled` | 九宫格（`[4,4,4,4]`） | 标准按钮常态、悬停、按下、禁用四态 |
| `tab` / `tab_active` | 九宫格（`[4,4,4,4]`） | 水平/侧栏页签未选中与激活态 |
| `tooltip` | 九宫格（`[4,4,4,4]`） | E3 富文本提示卡底板 |
| `bar_bg` | 九宫格（`[2,2,2,2]`） | 进度条、体征条与液柱槽背景轨 |
| `bar_energy` / `bar_progress` / `bar_good` / `bar_warn` | 整图拉伸 | 电力、加工、物流/正向、告警四类条带填充 |
| `slot` / `slot_hover` / `slot_selected` | 整图拉伸 | 物品槽常态、悬停与选中态 |
| `crosshair` | 整图拉伸 | 屏幕中心准星（`Layer::World`） |

---

[决策 0015 界面设计系统与双端渲染契约](../../decisions/0015-ui-design-system.md) · [美术风格指南](style-guide.md) · [材质包格式](resource-pack-format.md)
