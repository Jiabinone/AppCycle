# AppCycle

纯 Rust + **GPUI 0.3.0** 构建的原生 macOS 软件生命周期管理工具：聚焦应用管理、深度卸载、更新检测、垃圾清理与自启动项治理。无 Electron / WebView 负担，Release 安装包体积 **`6.0M`**。

## 核心特性

### 1. 全部应用与套件管理
- **极速启动 + 并发扫描**：基于快照缓存秒开界面，后台并行扫描 `/Applications`、`~/Applications`、`/System/Applications`（可选）。
- **精准体积计算**：采用 `st_blocks * 512` 统计真实物理占用，避免 APFS 稀疏文件（如虚拟机镜像）虚高。
- **套件分组与智能筛选**：按厂商/套件自动折叠去重；支持 **`全部` / `运行中` / `需更新` / `仅 Intel` / `Universal` / `大体积` / `久未打开` / `网页应用`**（存在 Safari Web App 时自动出现）。
- **Safari 网页应用专项识别**：独立识别 `com.apple.Safari.WebApp.*`，归入独立 **`Safari 网页应用`** 组、标记 `Web 容器` 并从 `Info.plist` 读取 `Manifest.start_url` 支持一键打开。
- **拖入 `.app` 即定位**：将任意 `.app` 拖入窗口即可自动定位管理。
- **应用级高频工具**：
  - **深度专业模式**：深挖关联数据与嵌套厂商残留（如 JetBrains / Navicat）。
  - **重置配置**：保留 `.app` 本体，一键清空非共享配置与缓存（带二次确认）。
  - **Universal 一键瘦身**：在 Apple Silicon 上通过 `lipo -thin arm64` 剥离 `x86_64` 分片并自动本地重签。
  - **签名与公证体检**：综合 `codesign --verify --deep --strict` 与 `spctl --assess` 校验签名健康状态。
  - **优雅退出 / 在 Finder 显示 / 移入废纸篓卸载**（支持关联同套件组件一并清理）。

### 2. 四源并发软件更新
- 并发检测 **Homebrew（CLI / Cask）**、**在线 Cask API**、**Sparkle XML Appcast** 与 **Electron** 更新源，自动按 `app_id` 去重。
- **版本精准比对**：综合 `CFBundleShortVersionString` 与 `CFBundleVersion`，避免 `build` 尾缀误报。
- **安全替换与自动回滚**：Sparkle / 直链更新前校验新旧版本 **`TeamIdentifier`** 一致性；替换前原子备份旧版为 `.app.appcycle_backup`，安装失败自动回滚。
- **忽略与跳过版本**：支持按应用忽略或跳过指定版本，后台定时静默检测（默认每 6 小时）并联动托盘数字角标与一次性系统通知。

### 3. 深度清理
- **全量缓存 & 安装包扫描**：覆盖 26+ 项常见开发/包管理缓存规则与动态 `~/Library/Caches` / `~/.cache`（`>= 10 MB`），递归扫描 `~/Downloads` / `~/Desktop` / `~/Documents` 下安装包（`.dmg/.pkg/.iso/.mpkg`）并自动跳过 `node_modules`/`target`/`testdata` 等开发目录。
- **安全清理策略**：内置分类折叠、组级操作与默认不勾选保护；区分 `仅选安全缓存` / `全选当前` / `清空`，执行前强制弹出防穿透二次确认弹窗。
- **SmartDelete 驻留监听**：后台巡检已安装应用变动，手动将 App 移入废纸篓时自动推送系统通知并提供顶部一键清理残留入口。

### 4. 自启动与后台驻留项
- 真实读取 `~/Library/LaunchAgents` 与 `/Library/LaunchDaemons`。
- **真实图标与分类徽标**：自动复用关联 `.app` 图标；无 `.app` 服务提供 `HB`（Homebrew）/ `JB`（JetBrains）/ `SY`（Apple）等圆角分类色标。
- **人类可读名称与实时状态**：自动简化 `homebrew.mxcl.*` / `sh.brew.*` / `jetbrains.*` 名称，解析 `launchctl list` 展示 **`运行中 · PID xxx`**。
- **失效/孤儿检测**：自动标记目标可执行文件已缺失的死 `.plist`（**`目标已失效`**）并置顶提醒。
- **筛选与快捷操作**：支持 `全部` / `已启用` / `已禁用` / `运行中` / `用户 Agent` / `系统 Daemon` / `异常失效` 筛选，以及 **`应用` 跳转 / `Finder` 定位 / `移除`（二次确认 + 管理员提权支持）**。

### 5. 菜单栏常驻、外观与操作记录
- **原生 Retina Template 菜单栏图标**：镂空细环设计，自动适配深浅系统菜单栏；支持显示待更新数量角标与快捷直达。
- **关闭窗口常驻托盘**：按 `⌘W` 或点击红叉自动隐藏窗口并移出 Dock（保留右上角托盘图标，规避 GPUI 关窗 TouchBar KVO 崩溃，重开毫秒级恢复）。
- **操作记录**：记录清理、卸载、重置、瘦身与配置变更历史，提供分类统计与废纸篓快捷入口。
- **本机可用空间健康卡**：侧边栏实时展示数据卷真实剩余空间与预警色。
- **深浅色双主题**：响应式三栏布局（最小窗口 `1080×640`），大小屏均无裁切。

## 键盘快捷键与命令面板

- **原生中文 IME**：主搜索框与 **`⌘K` 命令面板** 均基于 GPUI `EntityInputHandler` / `ElementInputHandler` 实现，完整支持拼音预编辑与中文选词。
- **自定义录制**：可在「设置 → 键盘快捷键」开启/关闭全局快捷键、录制改键（内置保留键与冲突检测）或一键恢复默认。

| 快捷键 | 功能 |
| :--- | :--- |
| `⌘K` | 打开 / 关闭 **命令面板**（模糊搜索动作或直达应用，支持中文） |
| `⌘/` | 呼出 / 关闭 **快捷键速查浮层** |
| `⌘W` | 关闭主窗口（常驻模式下隐藏至托盘，与点击红叉一致） |
| `⌘F`（可改） | 切换至「全部应用」并聚焦全选搜索框 |
| `⌘R`（可改） | 重新扫描本机应用与更新 |
| `⌘,`（可改） | 打开「设置」页面 |
| `⌘1` ~ `⌘5` | 快速切换 全部应用 / 软件更新 / 深度清理 / 自启动项 / 操作记录 |
| `↑` / `↓` | 列表上下切换选中项 |
| `Esc` | 关闭当前浮层/弹窗或清空搜索 |

## 项目结构

```text
AppCycle/
├── Cargo.toml                  # Workspace 根目录（Release 启用 opt-level="z" + fat LTO + strip）
├── crates/
│   └── appcycle-core/          # 与 UI 解耦的核心系统能力库
│       └── src/
│           ├── scanner.rs      # 并发应用扫描、Info.plist 与 Safari Web App URL 解析
│           ├── icon.rs         # .icns 提取与 PNG 图标缓存
│           ├── residuals.rs    # 关联残留与嵌套厂商残留扫描
│           ├── orphans.rs      # 孤儿残留保守扫描
│           ├── cleanup.rs      # 开发缓存与安装包递归扫描
│           ├── slimmer.rs      # Universal lipo 瘦身与签名/公证体检
│           ├── startup.rs      # LaunchAgents/Daemons 解析、白名单校验、PID 与启停/移除
│           ├── trash.rs        # /usr/bin/trash 废纸篓、受保护路径校验与永久删除
│           ├── homebrew.rs     # brew 检测与升级
│           ├── brew_api.rs     # Homebrew 在线 Cask API 更新探测
│           ├── sparkle.rs      # Sparkle Appcast 检测、Team ID 校验与回滚替换
│           ├── electron.rs     # Electron 应用更新检测
│           ├── watcher.rs      # SmartDelete 删除监听与系统通知
│           ├── process.rs      # 应用优雅退出、codesign 验签与剪贴板
│           ├── fs_utils.rs     # 真实物理占用、容量统计与 AppleScript 安全转义
│           ├── cache.rs        # 启动快照缓存
│           ├── settings.rs     # 设置持久化（JSON 向后兼容）
│           ├── history.rs      # 操作记录持久化
│           └── models.rs       # 领域模型、套件分组与 Safari Web App 逻辑
├── src/                        # GPUI 原生桌面界面
│   ├── main.rs                 # 应用入口、常驻托盘与窗口生命周期
│   ├── app_view.rs             # 根视图状态、后台调度与 .app 拖入处理
│   ├── app_actions.rs          # 扫描、缓存清理与批量更新动作
│   ├── search_input.rs         # 快捷键路由、录制模式与双输入框 IME Handler
│   ├── tray.rs                 # 原生 Template 菜单栏图标与 Dock/窗口显隐控制
│   ├── theme.rs                # 深浅色主题配色
│   ├── ui.rs                   # 复用基础组件
│   └── views/                  # 页面与弹窗（apps/updates/cleanup/startup/history/settings/command_palette/modals）
├── assets/                     # 应用图标 .icns 与单色 Template 托盘图标
└── scripts/
    ├── check.sh                # 质量门禁：fmt + clippy -D warnings + test
    ├── bundle.sh               # Release 构建、固定证书签名与体积阈值守护（<= 7.0M）
    └── install.sh              # 一键构建并覆盖安装至 /Applications/AppCycle.app
```

## 质量与安全基线

- **包体积**：`/Applications/AppCycle.app` **`6.0M`**（`bundle.sh` 守护阈值 `<= 7.0M`）。
- **代码治理**：全仓 **`15,649`** 行 Rust 代码，单文件均 **`<= 800`** 行；生产代码 `.unwrap()` / `.expect()` / `panic!()` 为 **`0`**。
- **质量门禁**：`./scripts/check.sh` 覆盖 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 与 **`65 passed; 0 failed`**（`appcycle` `4` + `appcycle-core` `61`）。
- **安全边界**：
  - 统一 `fs_utils::escape_applescript_string()` 过滤控制字符并转义引号与反斜杠。
  - `trash::is_protected_path()` 拦截 `..` 路径穿越、`/`、`/System/`、`/usr/`、`/bin/`、`/sbin/`、`/Library/Apple/`、`/private/var/db/` 与 `Safari.app`。
  - `startup::is_allowed_startup_plist()` 严格限定仅允许操作 `~/Library/LaunchAgents/` 与 `/Library/LaunchDaemons/` 下的 `.plist`。
  - 默认优先调用 `/usr/bin/trash` 移入废纸篓；在设置中关闭废纸篓保护需经高危二次确认弹窗，永久删除不穿透符号链接。

## 构建与安装

> 需安装 Xcode Metal Toolchain（如提示缺少 `metal`，先执行 `xcodebuild -downloadComponent MetalToolchain`）。

```bash
# 运行统一质量门禁（格式 / Lint / 单元测试）
./scripts/check.sh

# 开发模式运行
cargo run

# 构建 Release 并打包签名至 dist/AppCycle.app
./scripts/bundle.sh

# 一键构建并覆盖安装到 /Applications/AppCycle.app（自动重启）
./scripts/install.sh
```

## 隐私与签名提示

- 所有扫描、解析、设置与操作记录均在**本地完成**（配置位于 `~/Library/Application Support/com.appcycle.desktop/`），无任何遥测上报。
- 扫描 `~/Library/Containers` 等受保护目录可能需要开启 **系统设置 → 隐私与安全性 → 完全磁盘访问权限**。
- **避免重装重新授权**：在「钥匙串访问」创建一个名为 `AppCycle Local Dev` 的自签名代码签名证书后，`scripts/bundle.sh` 会自动优先使用该证书签名（也可通过 `APPCYCLE_CODESIGN_IDENTITY="证书名" ./scripts/install.sh` 指定），确保跨版本重装后 macOS TCC 权限持续有效。

## 社区与致谢

- 感谢 [LINUX DO](https://linux.do) 社区的支持、讨论与反馈。
- 本项目使用 [GPUI](https://github.com/zed-industries/gpui) 构建原生界面。
