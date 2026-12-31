# Spec: Homebrew 控制台升级 — 第三方 Tap 仓库管理与缓存清理干跑预演

## 1. 背景与痛点
- 在 `Discover -> Homebrew 控制台` 中：
  1. `Taps` 分组目前仅以纯文本展示 Tap 名称，用户无法分辨官方核心 Tap 与第三方自定义源，无法直达对应 GitHub 仓库查验来源，也无法一键安全执行 `brew untap` 移除废弃仓库。
  2. 顶部「清理缓存」按钮当前直接触发 `brew cleanup --prune=all`，用户在执行前无法预览将被删除的旧版本 Cellar 残留与下载包清单及预计释放空间。

## 2. 目标能力
### 2.1 核心领域层 (`crates/appcycle-core/src/brew_manage/tap_cleanup.rs`)
在 `crates/appcycle-core/src/brew_manage.rs` 挂载 `pub mod tap_cleanup;` 并重导出核心类型与函数（不新增任何外部 crate）：
1. **Tap 校验与来源推导**：
   - `pub fn is_valid_brew_tap_name(tap: &str) -> bool`：严格校验 `<owner>/<repo>` 两段式合法字符（仅允许 ASCII 字母、数字、`-`、`_`、`.`；禁止以 `-` 开头、空白、控制字符、`..` 或多余 `/`）。
   - `pub fn is_core_official_tap(tap: &str) -> bool`：不区分大小写识别 `homebrew/core`、`homebrew/cask`、`homebrew/services`、`homebrew/bundle`、`homebrew/command-not-found` 等官方核心 Tap，用于 UI 只读徽章与防误删保护。
   - `pub fn tap_github_url(tap: &str) -> Option<String>`：对合法 Tap 推导 GitHub 仓库地址（若 `<repo>` 已以 `homebrew-` 开头则生成 `https://github.com/<owner>/<repo>`，否则生成 `https://github.com/<owner>/homebrew-<repo>`）。
   - `pub fn untap_brew_repo(tap: &str) -> Result<String, String>`：拒绝非法名称与官方核心 Tap；调用 `brew untap -- <tap>`（附 `NO_COLOR=1`、`HOMEBREW_NO_AUTO_UPDATE=1`），执行摘要写入控制台日志。
2. **缓存清理干跑预演 (`brew cleanup --dry-run`)**：
   - 数据结构：
     ```rust
     #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
     pub struct BrewCleanupPreview {
         pub entries: Vec<String>,
         pub total_count: usize,
         pub summary_hint: Option<String>,
     }
     ```
   - `pub fn parse_brew_cleanup_dry_run(output: &str) -> BrewCleanupPreview`：解析 `Would remove: <path>`（以及常见 `==> This operation would free approximately ...` 汇总行），过滤噪声行并保留最多前 200 条路径（`total_count` 记录真实总数）。
   - `pub fn preview_brew_cleanup() -> Result<BrewCleanupPreview, String>`：调用 `brew cleanup --dry-run --prune=all`，合并解析 stdout/stderr。

### 2.2 桌面端 UI (`src/views/brew_hub_view/tap_cleanup.rs` + `src/views/brew_hub_view.rs` 极简接线)
- 使用模块内 `thread_local!` 状态机管理：
  - `cleanup_preview_open: bool`、`cleanup_preview_loading: bool`、`cleanup_preview: Option<Result<BrewCleanupPreview, String>>`；
  - `pending_untap: Option<String>`、`untap_busy: Option<String>`。
- **Taps 列表行升级**：
  - 展示 Tap 名称 + 语义徽章（「官方源 / Official」或「第三方 / Custom」）；
  - 行尾操作按钮（全部 `whitespace_nowrap()` + `flex_shrink_0()`）：
    - 「GitHub ↗」：调用 `appcycle_core::process::open_url` 打开推导仓库页；
    - 「复制 / Copy」：复制 Tap 名；
    - 第三方 Tap 展示「移除 / Untap」按钮，点击后在行内切换为「确认移除 / Confirm」+「取消 / Cancel」二次确认条；确认后后台执行 `untap_brew_repo`，成功后刷新 `refresh_brew_hub(cx)`、写入 `HistoryKind::Uninstall` 历史并 Toast 提示。
- **缓存清理干跑预演卡片**：
  - 顶部缓存清理按钮改为触发「预览清理 / Preview Cleanup」（或打开内联预演卡片），后台执行 `preview_brew_cleanup()`；
  - 卡片内展示：待清理项总数、Brew 给出的预计释放提示（如有）、前 12 条待删路径预览（使用 `shorten_home` 截断显示 + 剩余 `+N` 提示），以及「确认执行清理 / Run Cleanup」与「收起 / Close」按钮；若待清理条目为 0，明确提示「当前缓存已干净，无需清理」。
- **中英文 i18n**：所有新增文案通过 `pick_for(loc, zh, en)` 完整双语对齐。

## 3. 安全与技术护栏
- `src/views/brew_hub_view.rs` 当前 792 行，**严禁增加净行数超过 800 行**；仅替换 Taps 分支调用与顶部缓存按钮接线，新 UI 逻辑全部落在 `src/views/brew_hub_view/tap_cleanup.rs`。
- 生产代码禁止 `.unwrap()` / `.expect()` / `panic!()`。
- `untap_brew_repo` 禁止对官方核心 Tap 执行卸载，参数传递必须使用 `--` 分隔符防选项注入。

## 4. 验收标准
- 核心单测覆盖：Tap 合法性校验、官方核心源判定、GitHub URL 推导（含/不含 `homebrew-` 前缀）、`untap_brew_repo` 拦截非法/官方源、`parse_brew_cleanup_dry_run` 解析多行路径与预计释放提示及空输出。
- `cargo clippy --locked --workspace --all-targets -- -D warnings` 与 `cargo test --locked --workspace` 全绿，且 `./scripts/verify_guards.sh` 通过。
- Zero-Hijack `--nav discover`（切至 Homebrew 控制台）中英文深浅色模式视觉无溢出、无截断。
