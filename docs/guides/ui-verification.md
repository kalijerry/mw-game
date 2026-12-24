# UI 升级终验指南（暮锻曜仪）

本文档汇总 UI 升级系列（总览 `#3259`，终验单 `#3272`）的自动化回归门禁、验证平台与命令、实机/离屏核查表、`PaintCache` 基线以及当前尚未实机核验的受限项。

## 1. 验证环境与基线状态

- 平台：`macOS aarch64`（自动化无头验证，不依赖真实窗口或 GPU 设备）
- 工具链：Rust `1.92.0`、`python3 -B`
- 协同边界：本终验单只新增回归测试与验收文档，不修改 `crates/mw-ui/src/`、`client/` 业务源码或皮肤贴图资产；第二期像素风材质包 UI PR `#3931`（S15）与 `#3957`（S16）现已合入 `main`，并已并入本分支回归基线。

## 2. 7 维量化验收矩阵

| 验收维度 | 覆盖范围 | 断言阈值 / 通过条件 | 自动化入口 | 状态 |
| --- | --- | --- | --- | --- |
| WCAG 2.1 对比度 | 「暮锻」Dark、「瓷昼」Light（54 组）与「经典」Classic（合计 81 组） | 正文与功能墨水色 `≥ 4.5:1`，焦点环 `≥ 3.0:1`，禁止纯黑/纯白 | `crates/mw-ui/tests/design_system_regression.rs` | 已覆盖 |
| 3 档外观 Token | `Look::Dark` / `Light` / `Classic` / `Raw`、`Palette` 与 `LookCard` | 映射与 `ThemeTokens` 精确一致，裁切栈平衡，三档均可无头绘制 | `crates/mw-ui/tests/design_system_regression.rs` | 已覆盖 |
| 旧 `gui.json` 兼容 | 7 个标准色键、扩展键及默认包 18 个旧元素键 | 全部映射到结构化 `ColorToken`，默认包 `gui.json` 键完整且色值合法 | `crates/mw-ui/tests/design_system_regression.rs`、`tools/check_ui_env.py` | 已覆盖 |
| 无头 `TextMeasure` | `FallbackMeasure` 三字族、CJK、等宽数字、行高与 UTF-8 省略 | 同长度数字宽度严格一致，`ellipsize` 不超预算且不切碎字符 | `crates/mw-ui/tests/design_system_regression.rs` | 已覆盖 |
| `UiSound` 端到端 | 新增标准控件、饮食营养、铭刻附魔、五大专题站点与车队蓝图 | 单次操作单响去重，`draw()`/`draw_screen()` 零发声 | `crates/mw-ui/tests/ui_sound_new_screens.rs` | 已覆盖 |
| `Stage` 全域防重叠 | 6 组视口（`1920×1080` 至 `640×360`）常驻/动态/触屏浮层 | 全部入界、关键对零重叠、面板与模态输入阻断与 `Focus` 层级正确 | `client/desktop/tests/ui_hud_stage_regression.rs` | 已覆盖 |
| 双后端视觉一致 | macOS `wgpu` vs `metal` 实机截图对比 | 像素图标、九宫格、字体与留白视觉一致 | 实机人工采集（见第 5 节） | **未实机核验** |

## 3. 可复现验证命令

### 仓库根目录

```bash
python3 -B tools/check_names.py
python3 -B tools/check_structure.py
python3 -B tools/check_doc_links.py
python3 -B tools/check_i18n.py
python3 -B tools/check_ui_env.py
cargo fmt --all -- --check
cargo clippy -p mw-ui --test design_system_regression --test ui_sound_new_screens --locked -- -D warnings
cargo test -p mw-ui --test design_system_regression --test ui_sound_new_screens --locked
```

### `client/` 工作区

```bash
cd client
cargo fmt --all -- --check
cargo clippy -p mw-desktop --test ui_hud_stage_regression --locked -- -D warnings
cargo test -p mw-desktop --test ui_hud_stage_regression --locked
cargo test -p mw-uipaint -p mw-hudlayout --locked
```

注：日常合并前本机仅跑命名、结构、文档链接、格式与与改动直接相关的关键集成测试；完整工作区 clippy 与单元测试由 PR CI 负责。

## 4. `PaintCache` 静止帧基线

`client/uipaint/src/cache.rs` 实现 `PaintCache`，复用条件为以下字段全部未变：

- `DrawCmd` 与 `SkinSpan` 列表完全相等；
- `scale`、`origin`、`pixels_per_point`、`clip`、`layer`、`skin_rev` 与 `look` 均相等；
- 字体图集探针 `Arc<Galley>` 指针相等（图集重建后自动失效并重排）。

自动化基线（`client/uipaint/tests/cache.rs`）：

- 静止帧命中缓存时，图标来源回调次数为 **0**，不重新执行命令转换与文字排版；
- 命令变化、缩放/原点/DPI 变化或字体图集重建时自动失效重绘，输出与直接绘制 `paint()` 完全一致。

## 5. 实机 / 离屏核查表

具备图形设备的环境下，按以下清单补采截图并核对：

1. **暗色「暮锻」与浅色「瓷昼」切换**：标题页、背包与饮食面板、机器工控面板、库网终端、铭刻附魔三页签、五大专题站点（能源/蓝图/农牧/谐质/交易）、车队蓝图面板。
2. **双渲染后端对照（macOS）**：分别以 `--backend=wgpu` 与 `--backend=metal` 启动 `mw-game --agent`，采集上述界面的同视口截图，核对九宫格切片接缝、图标锐度、圆角高光与等宽数字对齐。
3. **离屏审计导出**：使用 `--audit <dir>` 导出五大域代表界面快照，检查无文字裁切、无徽章重叠、窄屏折叠合理。
4. **帧时间预算**：在 `F6` 探针面板观察静止打开复杂工业窗口时的 `draw` 开销，确认未因微动效导致帧时间明显回升。
5. **三外观与多分辨率 `Nearest` 锐利度核查（S15/S16 联动）**：在 `1280×720`、`1920×1080`、高分屏（`scale_factor = 1.5 / 2.0`）与窄屏视口下，确认默认包暗色「暮锻」/浅色「瓷昼」像素贴图边缘锐利无双线性发虚、`Classic` 外观干净回退，全部场景外壳（`panel_workbench`、`panel_enchant`、`panel_forge`、`panel_console`、`panel_cockpit`、`panel_hud` 等）与 24 枚语义像素图标对齐物理像素网格且零 `Primitive::Callback`。
6. **整包换肤与旧版 v1 资源包兼容复验（S16 联动）**：挂载自定义叠层资源包覆盖 `gui.json` 与 `textures/gui/*.png` 后热切换生效且 `PaintCache` 立即刷新，卸载恢复默认包无残留；旧版 v1 材质包（仅含 7 色键与 18 基础元素）通过回退链正常渲染、零报错（自动化基线见 `client/uipaint/tests/pixel_skin_pack_override.rs`、`crates/mw-ui/tests/s15_title_hud_skin.rs` 与 `crates/mw-ui/tests/scene_skin_spans.rs`）。

## 6. 未覆盖 / 受限项与剩余风险

- **无实机双后端截图**：当前自动化环境未启动真实桌面窗口执行 `--audit <dir>` 与 `wgpu`/`metal` 双后端视觉截图比对；视觉观感、字体抗锯齿与九宫格亚像素接缝仍需维护者或实机环境补验。
- **S15/S16 像素风实机复验**：`#3931`（S15）与 `#3957`（S16，`Closes #3809`）已合入 `main`；自动化端已纳入本分支并校验通过 `tools/check_ui_env.py`，但多分辨率与高分屏（`scale_factor = 1.5 / 2.0`）下的 `Nearest` 锐利度、经典回退、24 枚像素图标物理像素对齐及整包热切换观感仍需在具备图形设备的环境补做实机截图抽检。
- **`ui_hud_stage_regression.rs` 边界说明**：为避免触碰 `client/desktop/src/` 在途代码，该集成测试按 `client/desktop/src/overlay/` 现有常量与避让规则复刻 `Stage` 布局矩阵；若后续调整 `overlay` 常量，需同步核对 `overlay/tests_stage.rs` 与该回归测试。
- **独立 `mw-ui` 零图形依赖与 `mw-desktop --no-default-features` 构建**：由 `tools/check_structure.py` 与 PR CI 持续守门，未在本指南重复执行全工作区编译。
