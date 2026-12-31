# Ticket: 全局命令面板 (`⌘K`) 极客动作升级与模块化拆分

## 目标
端到端实现 `docs/specs/command-palette-power-actions.md`，将 `⌘K` 升级为高频运维动作中枢，并保持 `command_palette.rs` 精简在安全行数内。

## 严格范围（owned_paths）
- `src/views/command_palette.rs`
- `src/views/command_palette_actions.rs`（新建，作为 `command_palette.rs` 的 `#[path = "command_palette_actions.rs"]` 内部子模块）

## 实施清单
1. 新建 `src/views/command_palette_actions.rs`，实现 `PalettePrefixIntent`、`parse_prefix_intent`、`build_freeze_or_resume_items`、`build_reveal_app_items`、`match_power_global_commands` 以及对应单元测试。
2. 在 `src/views/command_palette.rs` 挂载 `mod actions;`，为 `PaletteAction` 新增 `ToggleFreezeFamily`、`RevealAppInFinder`、`RunDoctorCopyReport`、`CheckUpdatesNow` 并在 `execute_palette_action` 中完整接线（核对 `appcycle_core::doctor::run_system_doctor` 真实签名并避免阻塞主线程）。
3. 优化 `⌘K` 输入框占位提示与底部快捷语法提示（中英文双语 `pick_for` 对齐，不触碰 `src/i18n/`）。

## 验收标准
- `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --bin appcycle command_palette` 全部通过；
- `./scripts/verify_guards.sh` 通过（两文件均 ≤ 750 行，生产代码零 `.unwrap()`/`.expect()`/`panic!()`）；
- 合入主仓后验证 `--nav apps`（中英文深浅色）下主界面与 `⌘K` 交互无回归。
