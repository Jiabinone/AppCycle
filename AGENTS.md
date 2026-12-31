# AppCycle 项目规则

全程简体中文沟通；中大型需求先收敛 Spec 并拆成小 Ticket，单会话不跨越多个大阶段。

## 1. 架构与目录边界
- **Rust 2024 Workspace**：
  - `src/`：macOS 桌面主应用（`gpui` + `objc2-app-kit` + `tray-icon`），仅承载 UI、窗口与系统桥接；
  - `crates/appcycle-core/`：核心业务逻辑、进程/应用生命周期管理与可单测领域层（保持与 GPUI 解耦）；
  - `website/`：官方站点（React 19 + TypeScript + Tailwind CSS v4 + Vite + `pnpm`）；
  - `assets/`：应用图标（`icon.svg`、`icon_dark.svg` 等）；`docs/screenshots/`：产品截图；
  - `scripts/`：质量检查、打包、安装与发版脚本。

## 2. 验证命令
- **Rust 全项检查（提交前必跑）**：`./scripts/check.sh`（依次运行 `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace`）。
- **架构与依赖护栏**：改动依赖或边界时补跑 `./scripts/verify_guards.sh` 与 `./scripts/check_dependencies.sh`。
- **并发构建锁**：多 worktree / 后台演化场景统一通过 `APPCYCLE_BG_QOS=1 bash scripts/with-build-lock.sh <单条cargo命令>` 串行执行（自动复用主仓共享热 `CARGO_TARGET_DIR` 并以 `nice -n 10` 降优）。
- **Zero-Hijack 后台视觉验收**：`APPCYCLE_FAST_BUNDLE=1 ./scripts/bundle.sh` 后直接启动 `dist/AppCycle.app/Contents/MacOS/AppCycle --no-activate --no-tray --no-scan --nav <section> --lang <zh-Hans|en> --appearance <dark|light>`，配合 `peekaboo window list --pid` / `peekaboo see --no-elements --pid --window-id` 与 `decision-gate`（`ui-qa`）验收并 kill 隔离进程。
- **官网构建验收**：改动 `website/` 或 `assets/` / `docs/screenshots/` 后运行 `(cd website && pnpm run build)`（会自动同步图标与截图并执行 `tsc -b && vite build`），并在真实浏览器检查渲染与图片加载。

## 3. 协作、视觉与文档约定
- **视觉与交互品味**：macOS 桌面端与官网坚持克制、高质感的深色原生美学（参考 `orca.dev` 风格）；UI/动效改动按需结合 `apple-design`、`design-taste-frontend`、`emil-design-eng`、`review-animations`，截图可用 `decision-gate`（`ui-qa`）验收。
- **文档与官网分工**：`README.md`（默认中文）与 `README.en.md` 保持精简，仅留核心主图与 Star 趋势，详细功能展示沉淀到 `website/`。
- **版本与资源同步**：调整版本号时核对 `Cargo.toml` 与 `website/package.json` 及自动发布流程是否一致。

## 4. 不可妥协红线
- 遵循 `deny.toml` 依赖治理策略，优先采用最新稳定版工具链与依赖，同时保持 `--locked` 可复现构建。
- 界面文字面向最终用户，严禁把开发者内部备注渲染到 UI 或官网。
- 未经用户明确要求，禁止擅自执行 `./scripts/release.sh`、`git push` 或修改远程 GitHub Actions 运行记录。
- 提交遵循 `commit-msg-zh`（基于 `git diff --cached`，多个 `-m` 参数，无工具尾注）。
