# Spec: 应用详情「关联后台生态」全景卡片（启动项 + 系统扩展 + BTM 直达治理）

## 1. 背景与痛点
macOS 应用往往在后台埋设多层持久化组件：launchd 自启动代理（`LaunchAgents`/`LaunchDaemons`）、系统扩展（`SystemExtension`/`AppPlugin`）与 macOS 后台任务（BTM）。目前 AppCycle 应用详情页仅在安全画像标题旁显示一个静态的「关联扩展数」徽标，用户想查看某款应用到底注册了哪些自启动项、扩展和后台任务，或想直接关掉它的开机自启，必须离开应用详情页分别切换去「自启动」「系统扩展」「后台任务」三个子视图手动搜索核对，体验割裂。

## 2. 目标与范围
在应用详情右侧增强区新增可折叠「关联后台生态 / Linked Ecosystem」全景卡片，实现单应用视角的一站式透视与就地治理：
1. **Core 关联匹配引擎（`crates/appcycle-core/src/app_ecosystem.rs`）**：
   - 在 `crates/appcycle-core/src/lib.rs` 仅新增 1 行 `pub mod app_ecosystem;`。
   - 定义 `AppEcosystemSnapshot`：
     - `startup_items: Vec<StartupItem>`（匹配到的 launchd 启动项）
     - `extensions: Vec<SystemExtensionItem>`（匹配到的系统/应用扩展）
     - `btm_entries: Vec<BtmEntry>`（匹配到的 BTM 后台任务）
     - `total_count(&self) -> usize`、`enabled_startup_count(&self) -> usize`、`zombie_btm_count(&self) -> usize`
   - 实现精准多信号匹配函数 `collect_app_ecosystem(app: &AppEntry, startups: &[StartupItem], extensions: &[SystemExtensionItem], btm_entries: &[BtmEntry]) -> AppEcosystemSnapshot`：
     - **launchd 匹配**：按 `bundle_id`（小写前缀/精确匹配 `item.label`）、`app.path` 路径前缀（`item.program` 位于 `.app/` 内）以及规整化应用名与 `label` 尾段安全匹配（过滤过短词 `< 4` 字符防误匹配）；
     - **系统扩展匹配**：按 `ext.host_bundle_id == app.bundle_id` 或 `ext.identifier` 以 `bundle_id + "."` 开头，或 `ext.path` 位于 `app.path` 内；
     - **BTM 匹配**：按 `btm.host_bundle_id == app.bundle_id`、`btm.url_path` 位于 `app.path` 内或 `btm.linked_launchd` 命中已匹配启动项的 `label`；
     - 结果按启用态优先 + 名称字典序稳定排序并去重。
   - 实现 `format_app_ecosystem_markdown(app: &AppEntry, eco: &AppEcosystemSnapshot, loc: Locale) -> String`：输出结构化中英文 Markdown 清单，方便用户留档或排障分享。
2. **UI 全景卡片（`src/views/app_detail_extra/ecosystem.rs` + 极薄接线 `src/views/app_detail_extra.rs`）**：
   - 在 `src/views/app_detail_extra.rs`（676 行）仅新增 `mod ecosystem;` 与 1 行 `.child(self.render_app_ecosystem_card(app, cx))`（总计 ~680 行 ≤ 800）。
   - 卡片默认显示紧凑摘要头部（标题 + 三组计数徽章：`自启动 N` / `扩展 N` / `BTM N`，点击整行展开/折叠，状态保存在模块内 `thread_local!`）；
   - 展开后分区展示：
     - **开机自启动（launchd）**：列出每条关联项的名称/Label、作用域徽标与启停状态，并支持**就地一键切换启停**（复用 `self.toggle_startup_item_async` 或 `appcycle_core::startup::toggle_startup_item` 异步执行并刷新 `startup_items` + 写 `HistoryKind::Config` + Toast）；
     - **系统扩展（Extensions）**：若 `self.roadmap.extensions` 尚未加载，提供「扫描扩展 / Scan Extensions」轻量按钮按需触发；已加载时列出扩展类型与路径，并提供「前往扩展页 / Open Extensions」快捷跳转；
     - **后台任务（BTM）**：若 `self.roadmap.btm_entries` 尚未加载，提供「扫描 BTM / Scan BTM」按钮；已加载时列出条目类型、启用/僵尸状态徽章，并提供「前往 BTM / Open BTM」快捷跳转；
     - 头部右侧提供「复制生态清单 / Copy Ecosystem」按钮（将 `format_app_ecosystem_markdown` 复制到剪贴板并 Toast 提示）。

## 3. 安全与约束
- **零新增依赖**：完全复用现有内存状态与 Core 领域模型，零额外后台常驻扫描开销。
- **行数红线**：`src/views/app_detail_extra.rs` ≤ 690 行；新逻辑全部沉淀在 `crates/appcycle-core/src/app_ecosystem.rs` 与 `src/views/app_detail_extra/ecosystem.rs`。
- **生产代码安全**：零 `.unwrap()` / `.expect()` / `panic!()` / `xattr`；匹配规则避免把通用短名称（如 `"Go"`、`"Up"`）误关联到无关系统守护进程。
- **中英文与主题**：完整双语 `pick_for(loc, zh, en)` 与深浅色主题对比度适配。

## 4. 验收标准
- `app_ecosystem` 单测覆盖：bundle_id 匹配、`.app` 路径内嵌匹配、BTM 经 `linked_launchd` 关联匹配、短应用名防误匹配、去重与稳定排序、中英文 Markdown 报告格式化。
- `./scripts/verify_guards.sh` 与 `./scripts/check.sh` 全部通过。
- `--nav apps`（zh-Hans / en、dark / light）右侧详情卡片折叠/展开排版整洁、徽标与按钮无裁切。
