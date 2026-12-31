# 默认应用中心升级：分类快筛与任意扩展名/UTI/协议实时探测改绑

## 1. 背景与痛点
当前默认应用中心（`Settings -> 默认应用`）内置 16 个常用预设槽位，但在日常 macOS 开发与重度使用场景中：
1. 用户经常遇到预设之外的文件后缀或协议（如 `.rs`、`.toml`、`.ts`、`.tsx`、`.py`、`.log`、`.webp`、`.heic`、`.mkv`、自定义 UTI `public.rust-source` 或协议 `ssh://`、`vscode://`），想快速排查当前究竟是哪个 App 接管了它、本机有哪些已注册候选 App，并一键改绑——目前完全无法在 AppCycle 内完成，只能去 Finder 手动「显示简介 → 打开方式 → 全部更改」。
2. 预设槽位已扩至 16 项，缺少按分类（全部 / 浏览器与邮件 / 代码与文档 / 媒体与归档）快速筛选，视觉定位偏慢。

## 2. 目标与范围
1. **核心层原生探测与改绑引擎 (`crates/appcycle-core/src/default_apps/probe.rs`)**：
   - 新建独立子模块 `default_apps::probe`（在 `default_apps.rs` 仅加 `pub mod probe;` 与最小重导出，并将 `macos_ls` 内既有 FFI 封装设为 `pub(super)` 供复用，确保 `default_apps.rs` ≤ 750 行）。
   - 定义模型与纯逻辑/原生 FFI 函数：
     - `ProbeTargetKind { FileExtension, Uti, UrlScheme }`
     - `NormalizedProbeTarget { kind: ProbeTargetKind, display_label: String, query_spec: String, is_url_scheme: bool }`
     - `CustomHandlerProbeResult { raw_input: String, kind: ProbeTargetKind, resolved_spec: String, is_url_scheme: bool, current_bundle_id: Option<String>, current_app_name: String, candidates: Vec<DefaultAppCandidate> }`
     - `normalize_probe_input(raw: &str) -> Result<NormalizedProbeTarget, String>`：
       - 严格清洗空白并拦截空串、超长（>128 字符）或非法字符；
       - 识别 `scheme://` 或 `scheme:`（RFC 3986 合法 scheme 字符）→ `UrlScheme`；
       - 识别含 `.` 且不以 `.` 开头的标识符（如 `public.json`、`com.apple.pdf`）→ `Uti`；
       - 识别 `.ext` 或纯扩展名（如 `.rs`、`toml`、`tsx`）→ `FileExtension`，在 macOS 下优先通过 CoreServices `UTTypeCreatePreferredIdentifierForTag(kUTTagClassFilenameExtension, ext, NULL)` 零子进程解析真实系统 UTI（并内置常见开发后缀静态回退表如 `rs/toml/ts/tsx/py/go/log/webp/heic/mkv`）。
     - `probe_custom_handler(raw_input: &str, apps: &[AppEntry]) -> Result<CustomHandlerProbeResult, String>`：查询当前默认接管 App 及全部已注册候选 App（复用 `default_apps` 的应用显示名映射逻辑）。
     - `set_custom_handler(resolved_spec: &str, is_url_scheme: bool, bundle_id: &str) -> Result<(), String>`：校验 `is_valid_bundle_id` 与合法 spec 后调用原生 LaunchServices FFI 改绑。
   - 单元测试覆盖各种输入格式规范化、非法输入拒绝、扩展名/UTI/URL Scheme 分类逻辑与候选构建（不修改真实系统默认应用）。
2. **UI 分类快筛 + 实时探测改绑面板 (`src/views/default_apps_view/probe_bar.rs`)**：
   - 新建 `src/views/default_apps_view/probe_bar.rs`（≤ 460 行），使用模块内 `thread_local!` 状态维护：
     - 分类筛选态（全部 / 浏览器与邮件 / 代码与文档 / 媒体与归档）
     - 当前探测目标与结果卡片（`Option<CustomHandlerProbeResult>` / `Option<String>` 错误提示 / 加载态）
   - 提供一组高频率「开发者快捷探测胶囊」（如 `.rs`、`.toml`、`.ts`、`.py`、`.log`、`.webp`、`.mkv`、`ssh://`），一键即测即看当前归属与全部候选 App；同时支持「剪贴板粘贴探测 / Probe Clipboard」（读取剪贴板中的扩展名/UTI/URL 协议直接探测，无需改造全局 IME 输入槽位，零冲突且极速交互）。
   - 在探测结果展开卡中展示解析出的真实 UTI / Scheme、当前默认 App 徽章，以及所有候选 App 一键改绑按钮（点击改绑后自动刷新探测结果、写入 `HistoryKind::Config` 操作历史并弹 Toast）。
   - 在 `src/views/default_apps_view.rs` 中接入分类快筛胶囊栏与实时探测面板（保持 `default_apps_view.rs` ≤ 700 行）。

## 3. 非目标与红线
- 不修改 `crates/appcycle-core/src/lib.rs`、`src/search_ime.rs`、`src/views/roadmap_state.rs` 或 `src/i18n/settings.rs`（新增双语文案直接通过 `pick_for(loc, zh, en)` 收口在 `probe_bar.rs`）。
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()`，单文件严格 ≤ 800 行，零新增外部 crate。
- 所有胶囊与按钮使用 `whitespace_nowrap()` 并适配深浅色与中英文。

## 4. 验收标准
- `default_apps::probe` 单元测试全绿。
- `default_apps_view::probe_bar` 单元测试覆盖分类过滤匹配与快捷探测状态切换。
- `./scripts/verify_guards.sh` 与 workspace clippy/test 全绿。
