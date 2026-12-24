# AppCycle

纯 Rust + **GPUI 0.3.0** 构建的原生 macOS 软件全生命周期管理工具，覆盖**「发现 → 安装 → 接管 → 体检 → 更新/回滚 → 清理/重置 → 卸载 → 换机迁移」**完整闭环。无 Electron / WebView 负担，零遥测，Release 安装包体积约 **`6.8M`**。

---

## 界面预览

![AppCycle 全部应用与空间构成](docs/screenshots/apps.png)

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/discover.png" alt="4 源聚合软件发现" />
      <br />
      <strong>多源软件发现</strong>：聚合 Homebrew Cask / CLI / GitHub / 自定义源
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/brew-hub.png" alt="Homebrew 深度控制台" />
      <br />
      <strong>Homebrew 深度控制台</strong>：主动包、依赖、Cask、服务与 Tap 一站式管理
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/cleanup.png" alt="系统与开发缓存深度清理" />
      <br />
      <strong>深度清理</strong>：分类折叠管理多语言开发缓存、AI / Xcode / Docker 专项
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/space-lens.png" alt="GPUI 原生空间透视 Space Lens" />
      <br />
      <strong>空间透视（Space Lens）</strong>：彩色比例 Treemap 实时统计磁盘占用
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/extensions.png" alt="自启动项与扩展插件管理" />
      <br />
      <strong>自启动与扩展插件</strong>：launchd / BTM / Brew 服务与系统/浏览器扩展按宿主归组
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/command-palette.png" alt="全局 Cmd+K 命令面板" />
      <br />
      <strong>全局 <code>⌘K</code> 命令面板</strong>：支持中文拼音检索，键盘直达全部功能与应用
    </td>
  </tr>
</table>

---

## 核心特性

### 1. 发现软件 & Homebrew 深度控制台
- **4 源聚合发现**：Homebrew Cask、CLI Formula（毫秒级扫描本地 Cellar 标注已安装）、GitHub Releases（自动匹配 `arm64` 安装包）与可视化自定义源（原生中文 IME 表单、JSON 导入导出）。
- **Homebrew 深度控制台**（「发现软件 → Homebrew 控制台」）：区分主动安装（`brew leaves`）、自动依赖、已装 Cask、`brew services` 与第三方 `Tap 源`（支持原生中文搜索、跨组实时命中计数与空态直达），支持一键 `brew autoremove` 清理孤儿依赖、`brew cleanup` 清理下载缓存、卸载包与安全移出第三方 Tap（二次确认）以及服务启停重启。
- **底部实时 Console 日志抽屉**：点击左下角「日志」随时展开/收起，完整查看并一键复制 Homebrew 升级、接管、迁移与工具链更新原始输出。

### 2. 多源并发软件更新 & APFS 快照回滚
- **六源并发检测**：本地 Homebrew（Cask / Formula）、Sparkle XML Appcast、Electron、Mac App Store（iTunes Lookup API 零登录直查）、在线 Cask API，以及可选开启的**多语言开发工具链**（`rustup` / `npm -g` / `pnpm -g` / `cargo-update`）。
- **Homebrew 批量升级实时进度** & 外部 `.pkg` / App Store 自动完成监听；原生 `UNUserNotificationCenter` 系统横幅通知与托盘计数联动。
- **APFS CoW 更新前快照与一键回滚**：Sparkle/Electron 直链更新前自动（或在应用详情页手动）调用 `/bin/cp -cR` 创建 Copy-on-Write 快照（同卷近乎零额外占用，每应用默认保留 3 份）。创建时校验应用标识和代码签名，回滚前复核暂存包与开发者身份。创建失败会暂停更新，只有明确选择「继续更新」才会跳过本次快照，取消或超时都会停止。

### 3. 全部应用、Homebrew 接管与安全画像
- **Homebrew 软件接管**：采用 `CFBundleIdentifier` + `/Applications/<Name>.app` 双重校验，支持单应用或批量将手动安装软件无损接管到 Homebrew 统一管理。
- **全系列网页应用识别**：自动归组 Safari 与 Chrome / Edge / Brave / Vivaldi / Arc / Opera / 豆包 / Chromium 网页应用，读取绑定网址一键直达。
- **应用安全画像与 TCC 权限排障**：在详情页按需深度核验 Apple 公证状态（`spctl`）、`Team ID`、`Hardened Runtime`、`App Sandbox`、`plist` 真实 Entitlements 声明与关联扩展数，支持一键跳转隐私设置或按项重置 TCC 权限。
- **高频工具**：深度专业模式、重置配置、Universal `lipo -thin arm64` 一键瘦身、优雅退出、拖入 `.app` 即定位、关联套件一并卸载。

### 4. 深度清理、Project Purge 与 GPUI 空间透视
- **系统与专项清理**：26+ 项开发缓存、动态 `~/Library/Caches` / `~/.cache`、安装包、孤儿残留，以及 **AI 本地模型（Ollama / HuggingFace / LM Studio）、Xcode 归档与模拟器、Docker / OrbStack** 专项识别（专项默认不勾选、排除自动清理与一键全选，强制二次确认）。
- **项目构建产物清理（Project Purge）**：可配置多个代码根目录，精准识别静置超过阈值天数（0/7/14/30 天）且含项目标记文件的 `target`、`node_modules`、`.venv`、`.next`、`.gradle`、`Pods`、`dist`、`build`，按项目分组展示真实物理占用（`st_blocks * 512`）并安全清理。
- **GPUI 原生空间透视（Space Lens）**：并行统计目录真实磁盘占用，渲染彩色比例 Treemap 与占比排行，支持点击逐层下钻、面包屑返回、Finder 定位与安全移除（内置系统目录及 `.ssh`/`Keychains`/`Mail`/`Messages`/主流浏览器配置等高敏目录保护）。
- **SmartDelete 驻留监听**：手动将应用拖入废纸篓后自动弹出残留提醒横幅与系统通知。

### 5. 自启动、BTM 后台许可与扩展插件统一管理
- **launchd 自启动**：支持用户级 `LaunchAgents`（含中文文件名）与系统级 `LaunchDaemons`，通过 `launchctl print system` 与 `print-disabled` 准确显示 PID、运行状态与失效目标。
- **5 分钟会话级临时管理员授权 + 多选批量移除**：
  - 首次启停/移除系统级 `LaunchDaemon`、清理系统级残留扩展或刷新 BTM 数据库时弹出一次 macOS 原生管理员授权框，开启受限临时会话（5 分钟无操作自动过期、支持顶部「立即锁定」、退出 AppCycle 立即销毁）；
  - 会话有效期内**单个操作或批量移除多个系统级项均无需重复输密码**；
  - 绝不缓存用户密码、不向 `/Library/PrivilegedHelperTools` 安装任何持久化 root 服务；子进程强制 `env -i` 最小环境变量隔离，私有 `0700` 目录 + 一次性 256-bit 随机令牌（经 `0600` 临时文件读入后即刻销毁）+ `LOCAL_PEERCRED` 对端 UID 校验 + 严格操作白名单（仅限 `TOGGLE` / `REMOVE` / `REMOVE_EXT` / `DUMP_BTM`，强制 `O_NOFOLLOW`、`plutil` 真实属性核验与拦截 `com.apple.*`）。
- **macOS BTM 后台许可**：经 5 分钟会话级临时管理员授权只读解析 `sfltool dumpbtm`，自动按宿主分组、提取真实应用图标并支持中文搜索、还原系统匿名 `/Users/<uid>/` 路径，与本地应用/`launchd` 精确全路径交叉联动直管启停与移除；高破坏性的「重置 BTM 数据库（`sfltool resetbtm`）」不复用临时会话，始终独立要求管理员密码与强确认。
- **Brew 服务 & 扩展与插件**：同一页面联动 `brew services` 启停，集中查看系统扩展（`systemextensionsctl`）、App 插件（`pluginkit`）、输入法、QuickLook/Spotlight 及 Chrome/Edge/Brave/Arc 浏览器扩展（含真实扩展图标、宿主分组收缩与中文搜索，支持安全移除独立残留插件）。

### 6. 换机迁移、默认打开方式、托盘快捷面板与无头 CLI
- **换机迁移中心（Brewfile & JSON）**：一键生成含 Tap / `brew leaves` / Cask / App Store 注释的完整 `Brewfile` 与 `appcycle-apps.json` 清单；导入支持自动识别 Brewfile 与 AppCycle JSON 清单并与本机精准比对差异（Homebrew 项可批量自动安装，第三方 Tap 默认不自动勾选，手动/App Store 项按清单核对）。
- **默认打开方式管理**：通过 macOS CoreServices 原生接口一键查看与切换浏览器（HTTPS）、邮件、Markdown、JSON、纯文本、源码、PDF、图片、视频与压缩包的默认应用。
- **菜单栏常驻 & 快捷状态面板（Popover）**：原生 Retina Template 图标，支持弹出紧凑快捷面板查看本机空间、待更新速览、一键直达常用模块与切换深浅主题。
- **无头命令行伴侣（`appcycle` CLI）**：复用同一二进制，支持脚本化零弹窗调用（在「设置」可一键复制全局链接命令）：
  ```bash
  ln -sf /Applications/AppCycle.app/Contents/MacOS/AppCycle /opt/homebrew/bin/appcycle

  appcycle scan [--json]
  appcycle updates [--json] [--toolchain]
  appcycle adopt [--json]
  appcycle purge [--days 14] [--apply] [--yes] [--json]
  appcycle export brewfile|json
  appcycle brew [inventory|autoremove|cleanup]
  appcycle extensions [--json]
  appcycle space [PATH] [--json]
  appcycle rollbacks [--json]
  appcycle defaults [--json]
  ```

---

## 键盘快捷键与命令面板

全应用输入框（主搜索、发现搜索、Homebrew 控制台搜索、扩展与插件搜索、BTM 搜索、`⌘K` 命令面板、自定义源表单）均接入原生 macOS 中文 IME 输入法。

| 快捷键 | 功能 |
| :--- | :--- |
| `⌘K` | 打开 / 关闭 **命令面板**（模糊直达应用、换机迁移、Purge、空间透视、Brew 控制台、日志等） |
| `⌘/` | 呼出 / 关闭 **快捷键速查浮层** |
| `⌘W` | 关闭主窗口（常驻模式下隐藏至托盘） |
| `⌘Q` | 完全退出 AppCycle（自动清理临时管理员会话） |
| `⌘F` / `⌘R` / `⌘,`（可改） | 聚焦搜索 / 重新扫描 / 打开设置 |
| `⌘1` ~ `⌘5` | 切换 全部应用 / 软件更新 / 深度清理 / 自启动项 / 操作记录 |
| `Esc` | 关闭当前弹窗/浮层或清空搜索 |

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

- 在 [GitHub Releases](https://github.com/Jiabinone/AppCycle/releases) 下载最新 `AppCycle-<ver>-arm64-macos.zip` 并校验 `.sha256`。
- 应用内更新先核对 SHA-256 摘要和 Ed25519 签名，再校验包内版本、应用标识与代码签名。应用与暂存包在同卷原子交换，切换失败时保留原应用。

### 方式三：从源码自编译（推荐极客用户，可零成本永久保留磁盘权限）

> 需安装 Xcode Metal Toolchain（如提示缺少 `metal`，先执行 `xcodebuild -downloadComponent MetalToolchain`）。

```bash
# 1. 启用仓库自带 Git Hooks（提交前校验格式/密钥/800行红线）
git config core.hooksPath .githooks

# 2. 运行仓库守卫、依赖检查、格式、Clippy 和测试
./scripts/verify_guards.sh && ./scripts/check_dependencies.sh && ./scripts/check.sh

# 3. 构建并覆盖安装到 /Applications/AppCycle.app
./scripts/install.sh
```

---

## 隐私、完全磁盘访问权限（FDA）与零成本本地签名指南

- **本地数据**　AppCycle 不上报使用行为遥测。设置、回滚快照与操作记录保存在 `~/Library/Application Support/com.appcycle.desktop/`，扫描结果和软件目录等缓存保存在 `~/Library/Caches/com.appcycle.desktop/`。
- **联网查询**　默认启动时扫描，后台每 6 小时检查更新。App Store 查询会向 Apple 发送符合条件的应用 Bundle ID 和商店地区。Sparkle、Electron 会访问应用指定的更新地址，目录查询会访问 Homebrew，AppCycle 自身查新会访问 GitHub。搜索 GitHub（含「全部」下的非空搜索）会发送搜索词。可选工具链检测会调用本机工具访问其配置的服务。
- **离线模式**　在「设置 → 扫描范围与过滤」开启后，暂停应用及 AppCycle 自身查新，发现与接管仅用本地数据。CLI 的 `appcycle updates` 会返回非零退出码。已发出的请求可能继续完成，主动安装、升级、打开外部链接或操作第三方工具仍可能联网。仅关闭「后台定时检测更新」只停用定时任务。
- **完全磁盘访问权限检测**：AppCycle 直接探测系统级受 TCC 保护文件 `/Library/Application Support/com.apple.TCC/TCC.db` 及多路受保护目录，并在后台自动刷新授权状态。

### 发布签名机制与「完全磁盘访问权限」说明
由于开源版本目前未购买付费 Apple Developer Program（\$99/年）官方公证证书，从 **v0.1.7** 起，GitHub Releases 与 Homebrew 官方发布包改用作者维护的 **10 年期固定代码签名证书** 签名（采用 macOS 默认公钥指纹锚定，拒绝不安全的 `subject.CN` 弱校验）：
- **发布证书名称**：`AppCycle Local Dev`（有效期至 `2036-12-20`）
- **证书 SHA-1 指纹**：`f6215593f0fb040b3f6ec35e77a5a13f5a8e0754`
- **Designated Requirement**：`identifier "com.appcycle.desktop" and certificate leaf = H"f6215593f0fb040b3f6ec35e77a5a13f5a8e0754"`
- **安全双保险**：应用内自更新仍强制校验 **SHA-256 + 离线 Ed25519 公钥签名**。

**使用注意事项**：
- **首次安装**：因非 Apple 官方根证书颁发，首次打开仍需在 **系统设置 → 隐私与安全性** 点击「仍要打开」放行一次，并授予「完全磁盘访问权限」。
- **升级覆盖**：直接用新版覆盖 `/Applications/AppCycle.app` 或使用应用内自更新即可；**经全新陌生 macOS 虚拟机实测**，从 `v0.1.7` 起同证书升级可自动继承「完全磁盘访问权限」无需重复授权（仅从旧版 `v0.1.6` 首次切换，或个别异常场景仍提示「去开启权限」时，在系统设置里先点 `-` 删旧再点 `+` 重加并重启即可）。

### 极客自编译：本机永久不掉权限指南（一次配置，10 年有效）
如果你希望在本机从源码每次重新编译升级都 **100% 永久不掉完全磁盘访问权限**，只需在本机钥匙串建一张受本机信任的代码签名证书：

1. 打开 macOS 自带的 **「钥匙串访问」（Keychain Access）**；
2. 顶部菜单栏点击：**钥匙串访问 → 证书助理 → 创建证书…（Certificate Assistant → Create a Certificate…）**；
3. 按以下填写后点击「创建」：
   - **名称（Name）**：`AppCycle Local Dev`（脚本会自动识别）
   - **身份类型（Identity Type）**：`自签名根证书（Self Signed Root）`
   - **证书类型（Certificate Type）**：`代码签名（Code Signing）`
   - **有效期（推荐）**：勾选「让我覆盖这些默认值」，将有效期改为 `3650` 天（10 年），创建后建议导出 `.p12` 离线备份；
4. 在「登录（login）」钥匙串中找到刚创建的 `AppCycle Local Dev` 证书，双击展开「信任（Trust）」，将 **代码签名（Code Signing）** 设为 **「始终信任（Always Trust）」**；
5. 回到 AppCycle 仓库目录执行打包安装：
   ```bash
   ./scripts/install.sh
   ```
   `scripts/bundle.sh` 会自动检测到钥匙串中的 `AppCycle Local Dev` 证书并用默认公钥指纹 DR 签名（若你起了其他名字，可运行 `APPCYCLE_CODESIGN_IDENTITY="你的证书名" ./scripts/install.sh`）；
6. 在系统设置里给 AppCycle 授予一次「完全磁盘访问权限」后，**此后在本机无论重新编译升级多少次，macOS TCC 都会持续信任同一张证书，不再反复掉权限**。

---

## 质量与安全基线

- **包体积**：`/Applications/AppCycle.app` 约 **`6.8M`**（`scripts/bundle.sh` 体积告警阈值 `<= 7.0M`）。
- **工程门禁**：`./scripts/verify_guards.sh` 强制校验全仓单文件 `<= 800` 行、版本一致、生产代码 **0** `.unwrap()` / `.expect()` / `panic!()` / `xattr`；`./scripts/check.sh` 强制通过 `cargo fmt`、`clippy -D warnings` 与全量单元测试。
- **依赖检查**　CI 和发布流程使用 `./scripts/check_dependencies.sh` 检查锁定依赖的 RustSec 公告、许可证和来源。在 Apple Silicon 上，缺少指定版本的 `cargo-deny` 时，脚本会临时下载并校验 SHA-256，完成后清理。许可清单仅覆盖第三方依赖。
- **制品复核**　`scripts/release.sh` 在推送前强制验证 ZIP 及同目录的 `.sha256` 和 `.sig`。可独立运行 `cargo run --locked -p appcycle-core --bin appcycle-sign -- verify <ZIP路径> <版本号>`，无需发布私钥。
- **核心安全约束**：禁止任何 `xattr` 绕过 Gatekeeper 行为；绝不缓存管理员密码或安装持久化 root Helper；所有删除动作强制经过白名单、拒软链与受保护路径校验，默认走废纸篓且高危操作二次确认。

## 社区与致谢

- 感谢 [LINUX DO](https://linux.do) 社区的支持、讨论与反馈。
- 本项目使用 [GPUI](https://github.com/zed-industries/gpui) 构建原生界面。
