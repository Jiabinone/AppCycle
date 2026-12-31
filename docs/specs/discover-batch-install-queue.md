# 应用发现页装机勾选清单：批量静默安装队列与一键复制 Brewfile

## 1. 背景与目标
在 macOS 新机配置或工作站环境搭建时，用户常在「应用发现 / Discover」页连续搜索并安装多款 Homebrew Cask / Formula（如 `ghostty`、`raycast`、`ripgrep`、`fd`、`bat`）。当前每次只能单点安装一项，无法边搜边收集、批量串行静默安装或直接导出可复现的 `Brewfile`。

本需求在「应用发现」页引入轻量级「装机勾选清单（Install Queue）」：
- 支持跨搜索词累积勾选多款未安装的 Homebrew Cask / Formula（以及配置了 `cask` 字段的自定义源）；
- 底部浮出紧凑装机清单栏，支持一键串行批量安装（含实时进度条与随时取消）、一键复制标准 `Brewfile` 与一键清空；
- 保持零外部依赖、严格 token 安全校验与中英文双语对齐。

## 2. 核心领域设计（`crates/appcycle-core/src/discover/queue.rs`）
在 `crates/appcycle-core/src/discover.rs` 仅新增 `pub mod queue;`（保持 ≤ 775 行），所有队列模型与纯逻辑放在子模块 `crates/appcycle-core/src/discover/queue.rs`：

1. **数据结构**：
   - `DiscoverQueueEntry`：`{ key: String, source: DiscoverSource, id: String, name: String, version: String, cask_token: Option<String> }`
   - `DiscoverQueueSummary`：`{ total: usize, cask_count: usize, formula_count: usize }`
2. **核心函数**：
   - `is_batch_installable(item: &DiscoverItem) -> bool`：
     - 仅允许 `!item.installed` 且：
       - `DiscoverSource::Cask`（`is_valid_cask_token(&item.id)`）
       - `DiscoverSource::Formula`（合法 formula token：非空、≤ 128 字符、仅含 ASCII 字母数字及 `-` `_` `.` `+` `@` `/` 且不以 `-` 开头）
       - `DiscoverSource::Custom` 且 `item.badge` / `id` 携带有效 `cask:` token（同样通过 `is_valid_cask_token` 校验）
     - GitHub 开源项与无 `cask` 的纯外链自定义源返回 `false`（不可误选进批量静默安装队列）。
   - `queue_key_for_item(item: &DiscoverItem) -> String`：统一生成 `"{:?}:{}"` 唯一键。
   - `queue_entry_from_item(item: &DiscoverItem) -> Option<DiscoverQueueEntry>`：校验可批量安装后构造队列项。
   - `summarize_discover_queue(entries: &[DiscoverQueueEntry]) -> DiscoverQueueSummary`：统计总数、Cask 数与 Formula 数。
   - `build_discover_brewfile(entries: &[DiscoverQueueEntry]) -> String`：
     - 自动按 `brew "<formula>"` 与 `cask "<token>"` 分类、去重并按字母序稳定排序；
     - 过滤任何不合法 token（绝不拼接未校验字符或换行符）；
     - 若队列为空返回空字符串。

## 3. UI 状态与交互设计
1. **状态（`src/views/roadmap_state.rs`）**：
   - 新增 `DiscoverQueueState`（挂载到 `RoadmapState.discover_queue`）：
     - `entries: Vec<DiscoverQueueEntry>`（保留勾选顺序并按 `key` 去重）
     - `running: bool`
     - `cancel_flag: Option<Arc<AtomicBool>>`
     - `progress: Option<(usize, usize, String)>`（当前序号、总数、当前正在安装的应用名）
2. **卡片勾选（`src/views/discover_page.rs`）**：
   - 顶部增加 `mod batch_queue;`；
   - 对 `is_batch_installable(item)` 为 `true` 的卡片，在左侧图标前增加紧凑勾选框（复用 `crate::ui::checkbox`），点击切换加入/移出 `self.roadmap.discover_queue.entries`（批量安装进行中锁定勾选）；
   - 在 `render_discover_page` 滚动列表下方挂载 `self.render_discover_queue_bar(cx)`。
3. **底部装机清单栏（`src/views/discover_page/batch_queue.rs`）**：
   - 当队列非空或 `running == true` 时显示紧凑深/浅色自适应底栏（`card(p)` 样式，与页面保持视觉统一）：
     - **空闲态**：左侧显示「已选 N 项（Cask X · Formula Y）」及已选名称摘要（最多展示前 3 个名称 + `+K` 避免溢出）；右侧 3 枚 `whitespace_nowrap` 按钮：
       1. 「清空 / Clear」
       2. 「复制 Brewfile / Copy Brewfile」（调用 `build_discover_brewfile` + `copy_to_clipboard`，弹出 Toast 提示）
       3. 「批量安装 (N) / Install (N)」（无 Homebrew 且含 Formula 时提示复制安装 Homebrew 命令；否则后台串行调用 `install_discover_item`）
     - **运行态**：显示实时进度条与「正在安装 X/N · <Name>」，右侧显示「停止队列 / Stop」按钮（设置 `cancel_flag`，优雅中断后续项）。
   - 每项安装成功后：同步更新 `self.discover_results` 中对应条目的 `installed = true`、从队列移除该项、写入 `HistoryKind::Install` 历史记录；全部结束或取消后汇总 Toast 提示（成功数 / 失败数 / 跳过数）。

## 4. 安全与工程红线
- 生产代码严禁 `.unwrap()`、`.expect()`、`panic!()`、`xattr`；
- 所有涉及文件严格 ≤ 800 行，严禁修改 `src/views/mod.rs` 与 `src/app_view.rs`；
- 零新增外部 crate；
- 中英文双语文案完整对齐，按钮全部 `whitespace_nowrap()` 防止窄窗折行。

## 5. 测试验收标准
- `crates/appcycle-core/src/discover/queue.rs` 单元测试覆盖：
  - `is_batch_installable` 对 Cask / Formula / GitHub / 已安装项 / 非法 token（含 `;`、`..`、`-rf`、空格）的判定；
  - `build_discover_brewfile` 的分组、去重、稳定排序与非法 token 过滤；
  - `summarize_discover_queue` 计数正确性。
- 定向 `cargo clippy`、`cargo test` 与 `./scripts/verify_guards.sh` 全绿。
