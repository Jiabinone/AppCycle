# Spec: 软件更新中心多选定向批量升级与跳过运行中应用 (`updates-selective-batch-and-skip-running`)

## 1. 背景与痛点
当前「软件更新」页仅支持“全部更新 Homebrew”、“批量升级工具链”或逐条点击升级。当待更新项达到十余个时，用户常面临两个痛点：
1. 正在使用 IDE / 浏览器 / 通讯客户端时，不敢点“全部更新”以免强行中断工作，但逐个点击升级又很耗时；
2. 面对一批暂不想升大版本的软件，缺少一次勾选批量忽略的能力。

## 2. 目标与范围
1. **核心层定向升级规划引擎（`crates/appcycle-core/src/updates_report/plan.rs`）**：
   - 在 `crates/appcycle-core/src/updates_report.rs` 增加 `#[path = "updates_report/plan.rs"] pub mod plan;`（保持文件 ≤ 750 行）。
   - 提供稳定键函数 `update_selection_key(item: &UpdateItem) -> String`（基于来源、目标标识与 `to_version` 拼接，避免列表变动或版本变更后错选）。
   - 提供运行态匹配函数 `is_update_app_running(item: &UpdateItem, apps: &[AppEntry]) -> bool`（优先通过 `bundle_id` 精确匹配运行中 `AppEntry`，其次匹配同源应用名，忽略大小写；工具链项默认返回 `false`）。
   - 提供批量可升级判定 `is_selective_batch_upgradable(item: &UpdateItem) -> bool`（支持 `UpdateSource::Homebrew` 与 `UpdateSource::Toolchain` 自动串行升级；`AppStore` 与需交互安装的 `Sparkle` 归入 `skipped_unsupported` 明确提示）。
   - 提供纯函数 `build_selective_upgrade_plan(items: &[UpdateItem], selected_keys: &HashSet<String>, apps: &[AppEntry], skip_running: bool) -> SelectiveUpgradePlan`：
     - 返回 `brew_items: Vec<UpdateItem>`、`toolchain_items: Vec<UpdateItem>`、`skipped_running: Vec<String>`、`skipped_unsupported: Vec<String>`、`total_runnable: usize`；
     - 提供辅助函数 `collect_safe_selectable_keys(items: &[UpdateItem], apps: &[AppEntry], skip_running: bool) -> HashSet<String>` 一键勾选当前可见的安全可升级项。
2. **UI 层安全过滤与多选批量工具条（`src/views/updates_page/batch_bar.rs`）**：
   - 在 `src/views/updates_page.rs` 新增 `#[path = "updates_page/batch_bar.rs"] mod batch_bar;` 并仅做最小接线（主文件严格 ≤ 785 行），**不修改 `src/app_view.rs` 与 `src/views/updates_actions.rs`**。
   - 勾选集合、多选模式开关与「跳过运行中应用 / Skip Running」开关使用模块内轻量状态保存。
   - 交互设计：
     - 筛选胶囊栏右侧增加紧凑胶囊：「跳过运行中 / Skip Running」（开启时自动过滤运行中应用并在胶囊上标注隐藏数，或在多选模式下高亮「运行中 / Running」徽标提示）与「多选 / Select」切换按钮；
     - 开启多选模式后，每条待更新卡片左侧展示原生 `checkbox`，顶部显示紧凑批量工具条：
       - 「勾选安全可升级 / Select Safe」
       - 「升级选中 (N) / Upgrade Selected (N)」（串行先执行 `brew_items`、再执行 `toolchain_items`，复用现有 `batch_upgrade_progress` 进度条、`upgrading_all` 互斥锁、升级后刷新状态与 `HistoryKind::Update` 审计日志，若含被跳过的运行中或不支持项在 Toast 中明确告知）
       - 「忽略选中 (N) / Ignore Selected (N)」（批量写入 `settings.ignore_update`、保存设置并清空已忽略项勾选）
       - 「清空 / Clear」
     - 离线模式或正在批量升级时自动禁用执行按钮并给清晰视觉禁用态；全部按钮使用 `whitespace_nowrap()`，深浅色模式与中英文完整对齐。

## 3. 安全与非目标
- 生产代码严禁 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；
- 升级执行严格复用现有 `appcycle_core::homebrew::upgrade_brew_item`（或既有安全升级入口）与 `appcycle_core::toolchain::upgrade_toolchain_item`，严禁拼装任意 shell 命令；
- 零新增外部 crate 依赖；不修改 `src/app_view.rs` 与 `crates/appcycle-core/src/lib.rs`。

## 4. 验收标准
- `crates/appcycle-core/src/updates_report/plan.rs` 覆盖单测：稳定键生成、运行中应用匹配（含大小写与 bundle_id）、`skip_running` 开/关分流、跨 Homebrew+Toolchain 编排、AppStore/Sparkle 归入 `skipped_unsupported`、一键安全勾选集合；
- `./scripts/verify_guards.sh`、`cargo clippy`、`cargo test` 全绿；
- `--nav updates`（zh-Hans/en、dark/light）视觉排版紧凑无溢出。
