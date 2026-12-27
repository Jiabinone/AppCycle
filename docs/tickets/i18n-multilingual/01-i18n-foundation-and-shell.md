# 01: i18n 基础设施、系统语言跟随与桌面壳层双语贯通

**What to build:** 端到端贯通 AppCycle 多语言基础设施与桌面应用壳层（Tracer Bullet）。用户在设置中拥有「跟随系统（默认）/ 简体中文 / English」三档语言选项，启动时默认跟随 macOS 系统语言（未覆盖语种回退 English，并支持 `APPCYCLE_LANG` 环境变量覆盖）；切换语言后，侧边栏导航、设置页（含快捷键设置）、macOS 顶部应用菜单、菜单栏托盘右键菜单与悬浮提示、托盘快捷面板及后续系统通知即时刷新，无需重启应用；选项保留语种自称避免误切迷路，同时应用打包清单声明支持 `zh_CN` 与 `en`。

核心契约（设计阶段精简约定）：
- `AppLanguage`: `System | ZhHans | En`（默认 `System`，序列化为 `"system"` / `"zh-Hans"` / `"en"`）
- `Locale`: `ZhHans | En`
- `resolve_locale(setting: AppLanguage, env_override: Option<&str>, system_languages: &[String]) -> Locale`

**Blocked by:** None (can start immediately)

**Status:** done

- [x] 旧版配置文件缺失 `language` 字段时无缝兼容并默认 `System`，`"system"` / `"zh-Hans"` / `"en"` 序列化往返正确。
- [x] `resolve_locale` 单元测试覆盖全部优先级与边界：`APPCYCLE_LANG` 覆盖 > 显式设置 > 系统首选语言按序匹配（兼容 BCP-47、下划线与 POSIX `.UTF-8` 后缀，`zh*` 归并 `ZhHans`，`en*` 归并 `En`）> 未支持语种及空列表回退 `En`、非法覆盖值忽略。
- [x] 桌面端通过 macOS 原生首选语言接口采集系统语言（兼容「系统设置 → 语言与地区」单应用语言指定），核心层与 CLI 提供全局偏好及 POSIX 环境变量回退路径。
- [x] 建立零重型外部依赖的轻量静态字典底座与无锁全局活动语言存储，严格遵守单文件 `<= 800` 行与生产代码零 `unwrap` / `expect` / `panic!` 约束。
- [x] 侧边栏导航、设置页、快捷键设置页、macOS 应用菜单、托盘右键菜单与悬浮提示、托盘快捷面板框架及系统通知全部双语化；切换语言后无需重启即时更新全部可见壳层与托盘文本。
- [x] 语言选择器在英文与中文模式下均保留 `简体中文` / `English` 自称标签，打包 `Info.plist` 声明 `CFBundleLocalizations`（`zh_CN`、`en`）。
- [x] 全量 Rust 检查（格式化、clippy、测试）与仓库守卫脚本通过。
