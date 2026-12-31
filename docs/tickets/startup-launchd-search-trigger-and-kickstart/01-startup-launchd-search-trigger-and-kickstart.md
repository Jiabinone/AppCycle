# Ticket 01: Launchd 自启动实时检索、触发类型快筛与一键安全重载 (`startup-launchd-search-trigger-and-kickstart-01`)

## 目标
实现 `docs/specs/startup-launchd-search-trigger-and-kickstart.md`：在 `appcycle-core::startup::control` 实现 plist 触发类型解析、查询匹配与安全 `kickstart_user_agent`，并在桌面端为「自启动 → Launchd」补齐原生搜索框、触发类型快筛与行尾重载按钮。

## 严格边界 (`owned_paths`)
仅允许新增或修改以下文件：
- `crates/appcycle-core/src/startup.rs`（仅新增 `pub mod control;` 1 行，保持 ≤ 792 行）
- `crates/appcycle-core/src/startup/control.rs`（新建，建议 ≤ 380 行）
- `src/views/roadmap_state.rs`（新增 `InlineSearchKind::Startup` 与 `startup_search` 字段）
- `src/search_ime.rs`（补齐 `InlineSearchKind::Startup` 匹配分支）
- `src/search_input.rs`（补齐 `InlineSearchKind::Startup` 匹配分支）
- `src/views/extensions_search.rs`（新增 `render_startup_search_box`）
- `src/views/startup_page.rs`（轻量接入搜索框、触发快筛与重载按钮，总行数 ≤ 780）
- `src/views/startup_page/trigger_filter.rs`（新建，建议 ≤ 400 行）
- `docs/specs/startup-launchd-search-trigger-and-kickstart.md`
- `docs/tickets/startup-launchd-search-trigger-and-kickstart/01-startup-launchd-search-trigger-and-kickstart.md`

## 实现步骤
1. **Core 层 (`crates/appcycle-core/src/startup/control.rs`)**：
   - 实现 `StartupTriggerFilter`、`StartupTriggerFlags`、`parse_trigger_flags_from_dict`、`inspect_startup_trigger_flags` 与 `startup_item_matches_query`。
   - 实现 `build_kickstart_target` 与 `kickstart_user_agent`（强校验 `UserAgent` + 非受保护 + 已启用 + 非缺失二进制 + `is_allowed_startup_plist` + `is_valid_launchd_label` + 非 `com.apple.`，调用 `/bin/launchctl kickstart -k gui/<uid>/<label>`）。
   - 在 `crates/appcycle-core/src/startup.rs` 仅新增 1 行 `pub mod control;`。
   - 补充覆盖解析、匹配与安全护栏拦截的完整单元测试。
2. **原生搜索接线**：
   - 在 `src/views/roadmap_state.rs`、`src/search_ime.rs`、`src/search_input.rs`、`src/views/extensions_search.rs` 中按现有 `InlineSearchKind::Extensions` 模式增加 `InlineSearchKind::Startup` 与 `render_startup_search_box`。
3. **Launchd 触发快筛与重载 UI (`src/views/startup_page/trigger_filter.rs` + `src/views/startup_page.rs`)**：
   - 在 `trigger_filter.rs` 中维护缓存化的 plist 触发标志表、当前激活的 `StartupTriggerFilter` 及重载中的 label，避免重复磁盘 I/O。
   - 渲染紧凑的触发类型筛选行（`全部 / 开机自启 / 定时计划 / 守护保活 / 路径监听`）与用户级 Agent 行尾 `↻ 重载 / ↻ Reload` 按钮。
   - 在 `src/views/startup_page.rs` 组合状态筛选、关键词搜索与触发筛选，并将搜索框、触发筛选行、行尾重载按钮接入页面。
   - 补充触发筛选计数与按钮可用性单元测试。

## 验证清单
- [ ] `./scripts/verify_guards.sh` 通过（无超 800 行文件，生产代码无 `.unwrap()` / `.expect()` / `panic!()` / `xattr`）
- [ ] `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo fmt --all -- --check`
- [ ] `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo clippy --locked --workspace --all-targets -- -D warnings`
- [ ] `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked -p appcycle-core startup::control`
- [ ] `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh cargo test --locked --bin appcycle trigger_filter`
- [ ] 视觉验收视图：`--nav startup`（中英文 + 深浅色）
