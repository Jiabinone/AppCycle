# AppCycle

纯 **Rust** + **GPUI 0.3.0**（Metal 硬件加速）构建的原生 macOS 软件全生命周期与运行态治理工具。  
无 Electron / WebView 内存负担，零行为遥测，Release 安装包体积仅约 **`7.0M`**，一站式闭环覆盖：

> **发现 → 安装 → Homebrew 接管 → 多源更新 / APFS 快照回滚 → 运行监控 / 孤儿暗桩 / 本地端口治理 → 深度清理 / 重置 → 自启动 / BTM / 扩展插件 → 彻底卸载 → 换机迁移**

---

## 界面预览

### 双维核心视图：磁盘生命周期 × 实时物理内存治理

![全部应用：磁盘空间构成、实时运行内存与无损 Homebrew 接管](docs/screenshots/apps.jpg)

![运行监控：统一内存压力、XPC 责任链应用家族聚合、临时冻结与端口治理](docs/screenshots/runtime.jpg)

### 全模块能力总览

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/discover.jpg" alt="4 源聚合软件发现与 Homebrew 控制台" />
      <br />
      <strong>发现软件 & Homebrew 控制台</strong>：Cask / CLI / GitHub / 自定义源四源聚合
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/updates.jpg" alt="6 源并发软件更新与忽略规则" />
      <br />
      <strong>多源软件更新</strong>：Homebrew / App Store / Sparkle / Electron / 工具链并发检测
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/cleanup.jpg" alt="深度清理、Project Purge 与 Space Lens" />
      <br />
      <strong>深度清理</strong>：多语言开发缓存、Xcode / AI 专项、项目构建产物与空间透视
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/startup.jpg" alt="launchd 自启动、BTM 后台许可与扩展插件" />
      <br />
      <strong>自启动与后台驻留</strong>：launchd / BTM 后台许可 / Brew 服务 / 扩展插件一站式管理
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/history.jpg" alt="操作记录与空间释放审计时间线" />
      <br />
      <strong>操作记录</strong>：升级、清理、卸载与进程强退审计时间线（自动过滤常规扫描噪音）
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/settings.jpg" alt="安全策略、默认打开方式与换机迁移" />
      <br />
      <strong>设置与换机中心</strong>：废纸篓保护策略、默认打开方式切换与 Brewfile / JSON 换机迁移
    </td>
  </tr>
</table>

### 键盘效率交互与菜单栏常驻快捷面板

<table>
  <tr>
    <td width="38%" align="center">
      <img src="docs/screenshots/command-palette.jpg" alt="全局 Cmd+K 命令面板" />
      <br />
      <strong>全局 <code>⌘K</code> 命令面板</strong>：动作直达、拼音检索与 <code>:3000</code> 端口秒查杀
    </td>
    <td width="38%" align="center">
      <img src="docs/screenshots/shortcuts.jpg" alt="Cmd+/ 键盘快捷键速查" />
      <br />
      <strong><code>⌘/</code> 快捷键速查</strong>：支持自定义核心键位与 <code>⌘1 ~ ⌘7</code> 导航切页
    </td>
    <td width="24%" align="center">
      <img src="docs/screenshots/tray-popover.jpg" alt="菜单栏常驻快捷状态面板" />
      <br />
      <strong>菜单栏快捷面板</strong>：磁盘、统一内存大户一键快退与高频入口
    </td>
  </tr>
</table>

---

## 核心特性

### 1. 全部应用、双维透视与 Homebrew 无损接管
- **磁盘 × 内存双维透视**：同屏呈现应用本体与关联数据空间占比、实时物理内存占用（`ri_phys_footprint`）与进程数，支持按体积或实时运行内存排序，详情页可一键临时冻结或直达进程树。
- **无损接管到 Homebrew**：采用 `CFBundleIdentifier` + `/Applications/<Name>.app` 双重核验，支持单款或批量将手动下载安装的应用无损接管至 Homebrew Cask 统一管理升级。
- **全系列网页应用识别 & 套件归组**：自动折叠厂商套件（去重统计共享残留），识别 Safari 与 Chrome / Edge / Brave / Vivaldi / Arc / Opera / 豆包 / Chromium 网页应用并提取绑定网址一键直达。
- **安全体检与高频维护**：按需深度核验 Apple 公证状态（`spctl`）、`Team ID`、`Hardened Runtime`、`App Sandbox` 与真实 Entitlements，支持重置应用配置、按项重置 TCC 隐私权限、Universal `lipo -thin arm64` 架构瘦身、拖入 `.app` 即定位及关联套件联合卸载。

### 2. 运行监控、XPC 责任链聚合、孤儿暗桩与零 `lsof` 端口雷达
- **权威物理内存与 XPC 家族聚合**：纯 Rust 直连 macOS `libSystem`（`rusage_info_v4` `ri_phys_footprint`、`kern.memorystatus_vm_pressure_level`、`vm.swapusage` 与 `P_TRANSLATED` Rosetta 检测），与 macOS「活动监视器」同源；结合 `ppid` 32 跳祖先链与 macOS `responsibility` XPC 宿主溯源，自动将 `Helper / Renderer / 语言服务器` 及 `launchd` 代拉起的 `WebKit.WebContent` 沙盒渲染进程精准归并回真实宿主应用（如 Safari 或 Tauri / WKWebView 应用），拒绝伪科学 `sudo purge`。
- **基于内核身份复核的安全进程控制**：
  - **优雅退出与重启释放**：微秒级核对 `(uid, start_tvsec, start_tvusec, exe_path)` 后，通过 CoreServices `typeKernelProcessID` 精确按 `PID` 发送 `kAEQuitApplication`（3 秒超时，保留未保存文档提示且取消保存绝不误发 `SIGTERM`），支持一键「重启释放」回收长期运行膨胀内存；
  - **临时冻结 / 恢复（`SIGSTOP` / `SIGCONT`）**：瞬间将闲置大户 CPU 降至 `0%`（自动拦截输入法冻结以防阻塞全局键盘输入），内置 `O_NOFOLLOW` 持久化恢复表与退出 / `SIGINT` / `SIGTERM` 自管道自动解冻安全网，绝不遗留假死应用。
- **孤儿与后台常驻暗桩溯源**：交叉比对运行进程、已安装应用与 `launchd` 自启动配置，揪出位于废纸篓的卸载残余进程及主程序未打开仍在后台单飞的 `LoginItems / LaunchAgents` 暗桩，支持一键终止并跳转禁用自启动项。
- **零 `lsof` 本地端口雷达**：基于原生 `PROC_PIDFDSOCKETINFO` 与 `PROC_PIDVNODEPATHINFO` 毫秒级直读 TCP `LISTEN` / 固定 UDP 监听端口与项目工作目录 `cwd`，支持按前端 / 后端 / 数据库筛选，或在任意界面按 `⌘K` 输入 `:3000` 全局秒释放开发端口。
- **按需零功耗采样**：窗口隐藏或最小化待机时 **0 进程表轮询**；开启「统一内存压力临界提醒」后仅每 45 秒执行一次微秒级 `sysctl` 探针。

### 3. 发现软件 & Homebrew 深度控制台
- **4 源聚合发现**：聚合 Homebrew Cask、CLI Formula（毫秒级扫描本地 Cellar 标注已安装）、GitHub Releases（自动匹配 `arm64` 安装包）与可视化自定义源（原生中文 IME 表单、JSON 导入导出）。
- **Homebrew 深度控制台**（「发现软件 → Homebrew 控制台」）：清晰区分主动安装包（`brew leaves`）、自动依赖、已装 Cask、`brew services` 与第三方 `Tap 源`（支持中文实时搜索与跨组命中计数），一键执行 `brew autoremove` 清理孤儿依赖、`brew cleanup` 释放下载缓存、服务启停重启及第三方 Tap 安全移除。
- **底部实时 Console 日志抽屉**：点击左下角「日志」随时展开/收起，完整查看并一键复制 Homebrew 升级、接管、迁移与工具链更新原始终端输出。

### 4. 六源并发软件更新 & APFS CoW 快照回滚
- **六源并发检测**：本地 Homebrew（Cask / Formula）、Sparkle XML Appcast（强制校验 `SUPublicEDKey` / 摘要）、Electron、Mac App Store（iTunes Lookup API 零登录直查）、在线 Cask API，以及可选开启的**多语言开发工具链**（`rustup` / `npm -g` / `pnpm -g` / `cargo-update`）。
- **批量升级与智能监听**：支持单版本跳过、永久忽略规则管理、Homebrew 批量升级实时进度、外部 `.pkg` / App Store 更新自动完成核验，以及原生 `UNUserNotificationCenter` 横幅通知。
- **APFS CoW 更新前快照与一键回滚**：直链更新前自动（或在详情页手动）调用 `/bin/cp -cR` 创建 Copy-on-Write 快照（同卷近乎零额外磁盘占用，每应用默认保留 3 份）；回滚前严格复核开发者签名身份或 `CDHash`，快照创建失败必弹窗暂停由用户明确裁决。

### 5. 深度清理、Project Purge 与 GPUI 空间透视
- **系统与专项清理**：覆盖 26+ 类多语言开发工具链缓存、动态 `~/Library/Caches` / `~/.cache`（自动标注并保护运行中应用缓存）、下载区陈旧安装包、孤儿残留文件，以及 **AI 本地模型（Ollama / HuggingFace / LM Studio）、Xcode 归档与模拟器、Docker / OrbStack** 专项治理（高价值专项默认不勾选、排除一键全选并强制二次确认）。
- **项目构建产物清理（Project Purge）**：可配置多个代码根目录，精准识别静置超过阈值天数（0 / 7 / 14 / 30 天）且含项目清单标记的 `target`、`node_modules`、`.venv`、`.next`、`.gradle`、`Pods`、`dist`、`build`，按项目聚合真实物理块占用（`st_blocks * 512`）并安全回收。
- **GPUI 原生空间透视（Space Lens）**：多线程极速统计目录真实磁盘占用，渲染彩色比例 Treemap 与占比排行，支持点击逐层下钻、面包屑回退、Finder 定位与安全移除（内置系统路径及 `.ssh` / `Keychains` / `Mail` / `Messages` / 浏览器配置等高敏目录硬保护）。
- **废纸篓卸载残留监听**：手动在 Finder 将应用拖入废纸篓后，自动弹出关联残留清理提醒。

### 6. 自启动、BTM 后台许可与扩展插件统一治理
- **launchd 自启动**：覆盖用户级 `LaunchAgents` 与系统级 `LaunchDaemons`，结合 `launchctl print` 与 `print-disabled` 精确呈现运行 PID、真实启停覆盖态与失效二进制告警。
- **5 分钟会话级临时管理员授权 + 批量治理**：
  - 首次启停/移除系统级 `LaunchDaemon`、清理系统级残留扩展或刷新 BTM 数据库时调用一次 macOS 原生管理员授权框，开启 5 分钟空闲自动过期的受限会话（支持顶部「立即锁定」，退出 AppCycle 即刻销毁）；
  - 会话有效期内单次或批量操作多个系统级条目无需重复输入密码；
  - **零密码留存、零持久化 root 服务**：不向 `/Library/PrivilegedHelperTools` 安装任何常驻特权组件；辅助进程强制 `env -i` 隔离，采用私有 `0700` 目录 + 一次性 256-bit 随机令牌 + `LOCAL_PEERCRED` UID 核验 + `O_NOFOLLOW` 与 `plutil` 真实属性白名单（严禁触碰 `com.apple.*`）。
- **macOS BTM 后台许可 & 扩展与插件**：可视化解析 `sfltool dumpbtm` 并按宿主折叠分组、补全真实应用图标与中文搜索（高危 `sfltool resetbtm` 始终独立要求管理员密码与强确认）；同页集中管理 Brew 服务、系统扩展（`systemextensionsctl`）、App 插件（`pluginkit`）、输入法、QuickLook 及 Chrome / Edge / Brave / Arc 浏览器扩展。

### 7. 菜单栏快捷面板、换机迁移、默认打开方式与无头 CLI
- **菜单栏常驻 & 快捷状态面板（Popover）**：原生 Retina Template 状态栏图标，动态跟随图标居中弹出快捷卡片，一眼掌握可用磁盘空间、统一内存压力（支持一键快退 Top 2 内存大户）、更新状态与四大高频模块直达。
- **换机迁移中心 & 默认打开方式**：一键导出含 Tap / `brew leaves` / Cask / App Store 注释的 `Brewfile` 与 `appcycle-apps.json`，导入清单自动与新机比对差异批量装回（第三方 Tap 默认不自动勾选）；支持通过 CoreServices 原生切换 HTTPS 浏览器、邮件及常见代码/文档/媒体格式的默认打开应用。
- **无头命令行伴侣（`appcycle` CLI）**：复用同一二进制，零 GUI 弹窗、免疫 `BrokenPipe` 与终端转义序列注入，开箱支持自动化脚本与 `--json` 管道处理：
  ```bash
  # 可在「设置」一键复制软链命令加入 PATH
  ln -sf /Applications/AppCycle.app/Contents/MacOS/AppCycle /opt/homebrew/bin/appcycle

  appcycle scan [--json]                           # 扫描应用、可清理项与自启动状态
  appcycle updates [--json] [--toolchain]          # 多源检测全部可用软件与工具链更新
  appcycle adopt [--json]                          # 检测可无损接管到 Homebrew 的手动应用
  appcycle purge [--days 14] [--apply] [--yes] [--json]  # 扫描或清理静置项目构建产物
  appcycle export [brewfile|json]                  # 导出换机 Brewfile 或完整应用清单 JSON
  appcycle brew [inventory|autoremove|cleanup] [--json]  # Homebrew 全景、孤儿依赖与缓存清理
  appcycle extensions [--json]                     # 列出系统扩展、App 插件与浏览器扩展
  appcycle space [PATH] [--json]                   # 分析指定目录真实物理空间占比
  appcycle rollbacks [--json]                      # 列出本地 APFS 更新前快照
  appcycle defaults [--json]                       # 查看常用协议与文件类型默认打开方式
  appcycle ps [--orphans] [--cpu] [--limit N] [--json]   # 查看统一内存压力、应用家族排行或孤儿暗桩
  appcycle ports [PORT] [--kill] [--force] [--json]      # 零 lsof 查看本地监听端口或一键释放
  ```

---

## 键盘快捷键与命令面板

全应用所有输入框（全部应用、发现软件、运行监控、Homebrew 控制台、扩展与插件、BTM 后台许可、`⌘K` 命令面板与自定义源表单）均完整接入 macOS 原生中文 IME 输入法。

| 快捷键 | 功能说明 |
| :--- | :--- |
| `⌘K` | 打开 / 关闭 **全局命令面板**（模糊直达应用与功能、输入 `:3000` 全局秒释放监听端口） |
| `⌘/` | 呼出 / 关闭 **键盘快捷键速查浮层** |
| `⌘1` ~ `⌘7` | 依次切换：**全部应用 / 发现软件 / 软件更新 / 深度清理 / 自启动项 / 运行监控 / 操作记录** |
| `⌘F` / `⌘R` / `⌘,` | 聚焦当前页搜索框 / 重新扫描本机应用 / 打开设置页面（支持在设置中自定义录制） |
| `⌘W` | 关闭主窗口（开启菜单栏常驻时自动隐藏至托盘待机） |
| `⌘Q` | 完全退出 AppCycle（自动解冻全部挂起进程并销毁临时管理员会话） |
| `↑` / `↓` · `Esc` | 应用列表上下快速切换 · 关闭当前弹窗/浮层或清空搜索 |

---

## 安装与构建

### 方式一：通过 Homebrew Tap 安装

```bash
brew tap jiabinone/tap
# Homebrew 7+ 首次安装第三方 Tap 需先信任：
brew trust jiabinone/tap
brew install --cask jiabinone/tap/appcycle
```

### 方式二：GitHub Releases 与应用内自更新

- 前往 [GitHub Releases](https://github.com/Jiabinone/AppCycle/releases) 下载最新 `AppCycle-<ver>-arm64-macos.zip`（附 `.sha256` 与 `.sig` 离线签名）。
- 应用内自更新先强制核对 **SHA-256 摘要 + Ed25519 离线公钥签名**，再校验包内版本、`CFBundleIdentifier` 与代码签名，通过同卷原子交换升级，校验不通过或异常时自动保留原应用。

### 方式三：从源码自编译（推荐极客用户，可零成本永久保留磁盘权限）

> 需安装 Xcode Metal Toolchain（如编译提示缺少 `metal`，先执行 `xcodebuild -downloadComponent MetalToolchain`）。

```bash
# 1. 启用仓库自带 Git Hooks（提交前自动校验格式、敏感文件与单文件 800 行红线）
git config core.hooksPath .githooks

# 2. 运行仓库安全守卫、依赖审计、格式检查、Clippy (-D warnings) 与全量单元测试
./scripts/verify_guards.sh && ./scripts/check_dependencies.sh && ./scripts/check.sh

# 3. Release 编译、签名并覆盖安装到 /Applications/AppCycle.app
./scripts/install.sh
```

---

## 隐私、完全磁盘访问权限（FDA）与零成本本地签名指南

- **零遥测与本地存储**：AppCycle 不收集、不上报任何使用行为遥测。配置文件、APFS 回滚快照与操作记录存储在 `~/Library/Application Support/com.appcycle.desktop/`；图标与扫描快照缓存在 `~/Library/Caches/com.appcycle.desktop/`。
- **按需联网边界**：默认启动时扫描并在后台每 6 小时检测更新（App Store 查询仅向 Apple 发送符合条件的应用 Bundle ID 与商店地区；Sparkle / Electron 访问应用自身声明的更新源；目录与自更新访问 Homebrew / GitHub）。开启「设置 → 离线模式」后暂停全部自动联网查新，仅使用本机数据。
- **完全磁盘访问权限（FDA）检测**：直接探测受 TCC 保护路径并在后台自动同步授权状态，用于精准统计 Safari / Mail 等受保护沙盒容器体积与清理残留。

### 发布签名机制与升级权限继承说明
由于开源项目未购买付费 Apple Developer Program（99 美元/年）公证证书，从 **v0.1.7** 起，官方发布包统一使用作者维护的 **10 年期固定代码签名证书** 签名（采用 macOS 公钥指纹锚定，拒绝不安全的 `subject.CN` 弱名称校验）：
- **发布证书名称**：`AppCycle Local Dev`（有效期至 `2036-12-20`）
- **证书 SHA-1 指纹**：`f6215593f0fb040b3f6ec35e77a5a13f5a8e0754`
- **Designated Requirement**：`identifier "com.appcycle.desktop" and certificate leaf = H"f6215593f0fb040b3f6ec35e77a5a13f5a8e0754"`

**首次安装与后续升级注意事项**：
1. **首次安装**：因非 Apple 官方根证书签发，首次打开需前往 **系统设置 → 隐私与安全性** 点击一次「仍要打开」，并在「完全磁盘访问权限」中勾选 AppCycle。
2. **后续升级自动保留权限**：直接用新版覆盖 `/Applications/AppCycle.app` 或使用应用内自更新即可，**请勿手动去系统设置里点 `-` 删除旧记录**——同证书公钥指纹升级会自动继承已授予的「完全磁盘访问权限」。

### 极客自编译：本机永久不掉权限指南（一次配置，10 年有效）
如果你在本机从源码自行编译升级，只需在 macOS 钥匙串创建一张受本机信任的代码签名证书，即可实现每次重新编译安装 **100% 永久继承 TCC 磁盘权限**：

1. 打开 macOS 自带的 **「钥匙串访问」（Keychain Access）**；
2. 顶部菜单栏点击：**钥匙串访问 → 证书助理 → 创建证书…**；
3. 按以下信息填写并创建：
   - **名称**：`AppCycle Local Dev`（打包脚本会自动优先匹配该名称）
   - **身份类型**：`自签名根证书（Self Signed Root）`
   - **证书类型**：`代码签名（Code Signing）`
   - **有效期（推荐）**：勾选「让我覆盖这些默认值」，将有效期设为 `3650` 天（10 年），创建后建议导出 `.p12` 妥善备份；
4. 在「登录」钥匙串中双击刚创建的 `AppCycle Local Dev` 证书，展开「信任（Trust）」，将 **代码签名** 设为 **「始终信任（Always Trust）」**；
5. 回到仓库根目录执行 `./scripts/install.sh`（若使用了自定义证书名，可传 `APPCYCLE_CODESIGN_IDENTITY="你的证书名" ./scripts/install.sh`）；
6. 首次在系统设置中授予 AppCycle「完全磁盘访问权限」后，此后本机任意重新编译覆盖安装均自动保持绿灯授权。

---

## 质量与安全基线

- **轻量体积硬门禁**：`/Applications/AppCycle.app` 整包约 **`7.0M`**（`scripts/bundle.sh` 设有 `<= 7.5M` 硬门禁，超限自动中止打包）。
- **静态守卫与测试覆盖**：`./scripts/verify_guards.sh` 强制校验全仓单 `.rs` 文件 `<= 800` 行、版本号一致、生产代码 **0** `.unwrap()` / `.expect()` / `panic!()` / `xattr`；`./scripts/check.sh` 强制通过 `cargo fmt`、`clippy -D warnings` 与 **184 项**自动化单元测试。
- **纵深防御红队基线**：
  - 全仓不可信 `.plist` 统一经 `O_NOFOLLOW | O_NONBLOCK` + `2 MiB` 物理上限 + 零堆分配节点（`32,768`）与解码字节（`4 MiB`）双预算预检解析，阻断软链越界、FIFO 管道阻塞与 `bplist` DAG 共享引用内存炸弹；
  - 图标提取校验逐级私有缓存目录属主与 `0o022` 写位，采用 `O_CREAT | O_EXCL | O_NOFOLLOW` 独占临时文件 + PNG 魔数核验原子 `rename`、`/usr/bin/sips` 3 秒超时强杀及独立短命子进程主线程 AppKit 隔离；
  - 依赖供应链由 `./scripts/check_dependencies.sh`（`cargo-deny` SHA-256 校验）持续审计 RustSec 漏洞公告、许可证与来源；发布制品由 `appcycle-sign verify` 强制离线校验 `.sha256` 与 Ed25519 `.sig`。

## 社区与致谢

- 感谢 [LINUX DO](https://linux.do) 社区佬友们的支持、讨论与实战反馈。
- 界面基于 [GPUI](https://github.com/zed-industries/gpui) 构建。
