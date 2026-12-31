# 全局命令面板 (`⌘K`) 极客进化：进程家族秒冻结/解冻、应用 Finder 定位与一键系统体检

## 1. 背景与痛点
- AppCycle 的全局命令面板（`⌘K`，`src/views/command_palette.rs`）已支持 `:3000` 端口秒查杀、页面跳转与应用详情直达，但重度开发者在高频运维时仍存在明显操作断层：
  1. 发现某款应用（如 Chrome / Electron IDE / Docker）狂吃内存或 CPU 时，无法在 `⌘K` 中直接输入 `freeze <关键词>` / `冻结 <关键词>` 毫秒级冻结进程家族或 `resume <关键词>` / `解冻 <关键词>` 恢复；
  2. 想快速在 Finder 中定位某款 `.app` 安装路径（`reveal <应用名>` / `定位 <应用名>`），必须先打开应用详情再点按钮；
  3. 无法在 `⌘K` 中直接触发「一键运行全机健康体检并复制 Markdown 报告（Doctor）」或「立即检查全部软件更新」。
- 同时 `src/views/command_palette.rs` 当前已 705 行，需要通过拆分纯匹配与意图解析逻辑到内部子模块 `src/views/command_palette_actions.rs`，确保主文件瘦身并长期远离 800 行红线。

## 2. 目标与架构设计
### 2.1 纯意图解析与动态动作子模块 (`src/views/command_palette_actions.rs`)
- 通过在 `src/views/command_palette.rs` 顶部声明 `#[path = "command_palette_actions.rs"] mod actions;` 挂载为内部子模块（**无需修改 `src/views/mod.rs` 或 `src/i18n/`**）。
- 定义结构化命令意图 `PalettePrefixIntent`（纯函数 `parse_prefix_intent(raw_query: &str) -> Option<PalettePrefixIntent>`）：
  - `Freeze(String)`：匹配前缀 `freeze ` / `冻结 `（大小写不敏感，去除首尾空白；允许仅输入 `freeze` / `冻结` 列出当前未冻结 Top 6 非受保护活跃进程家族）；
  - `Resume(String)`：匹配前缀 `resume ` / `thaw ` / `解冻 ` / `恢复 `（允许无参数列出全部当前已冻结进程家族）；
  - `RevealApp(String)`：匹配前缀 `reveal ` / `finder ` / `定位 `（按应用名或 `bundle_id` 模糊匹配已安装应用，最多返回 6 条）。
- 提供纯函数构建动态 `PaletteItem` 列表：
  - `build_freeze_or_resume_items(families: &[AppFamilyUsage], needle: &str, want_frozen: bool, loc: Locale) -> Vec<PaletteItem>`：
    - 严格跳过 `is_protected` 的受保护系统家族；
    - 展示家族名称、物理内存占用与进程数，命中动作直接派发 `PaletteAction::ToggleFreezeFamily { family_key }`；
    - 若无匹配且为 `Resume`，给出清晰中英双语空状态提示项（回车跳转到运行监控页）。
  - `build_reveal_app_items(apps: &[AppEntry], needle: &str, loc: Locale) -> Vec<PaletteItem>`：
    - 展示应用图标、名称、版本与精简路径，命中动作派发 `PaletteAction::RevealAppInFinder { path, name }`。
  - `match_power_global_commands(loc: Locale, query: &str) -> Vec<PaletteItem>`：
    - 新增两项高杠杆内置动作命令（支持中英双语关键词检索）：
      1. `RunDoctorCopyReport`（关键词：`doctor` / `health` / `体检` / `健康检查` / `诊断`）—— 后台执行 `appcycle_core::doctor::run_system_doctor` + `format_doctor_markdown`，自动复制到剪贴板并弹含健康分与问题数的双语 Toast；
      2. `CheckUpdatesNow`（关键词：`check updates` / `update` / `检查更新` / `升级`）—— 切换到更新页并在空闲且非离线模式下立即触发更新检查。

### 2.2 命令面板主视图接入 (`src/views/command_palette.rs`)
- `PaletteAction` 扩展：
  - `ToggleFreezeFamily { family_key: String }` -> 调用已有 `self.action_toggle_freeze_family(family_key, cx)`；
  - `RevealAppInFinder { path: String, name: String }` -> 调用 `appcycle_core::trash::reveal_in_finder(&path)` 并弹双语 Toast；
  - `RunDoctorCopyReport` -> 后台线程运行 `run_system_doctor(&self.apps, &self.startup_items, &self.cleanup_items, &self.runtime.snapshot)`（或复用已有签名）并调用 `copy_text_to_clipboard` 写入剪贴板、弹双语 Toast；
  - `CheckUpdatesNow` -> 切到 `NavSection::Updates` 并调用已有检查更新入口。
- 当用户输入 `freeze` / `resume` / `reveal` 前缀时，在 `command_palette_items` 中置顶展示对应高优先级动作项；在输入 `freeze` / `resume` 且运行态快照尚为空时，安全提示或按需刷新。
- 更新 `⌘K` 弹窗输入框占位符与底部快捷提示条，简洁展示 `:3000`、`freeze`、`reveal`、`doctor` 语法（中英双语对齐，单行不溢出）。

## 3. 安全与质量红线
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`。
- 零新增外部 crate，`src/views/command_palette.rs` 与 `src/views/command_palette_actions.rs` 均严格 ≤ 750 行。
- 严格遵守进程保护红线：绝不允许通过 `⌘K` 冻结 `is_protected == true` 的系统/输入法/桌面进程家族。
- 单元测试覆盖：`parse_prefix_intent`（中英文前缀、大小写、无参数与前后空白）、`build_freeze_or_resume_items`（过滤受保护家族、区分冻结/未冻结状态、模糊匹配）、`build_reveal_app_items`、`match_power_global_commands`（中英关键词命中）。
