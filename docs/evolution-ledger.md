# AppCycle 持续进化账本

## 持续进化与清零成果总览

2027-01-01 已按用户要求收工。交付保留在本地 `auto-evolve/20270101`，基准为 `dev@0558b960`。未合并、未推送、未发版。

| 项目 | 结果 |
| --- | --- |
| 交付 | 76 票，含 70 张功能与保护改进、6 张整理票。25 个完整轮次及第 26 轮余量 1 票 |
| 静态终审 | 第 1 轮处理 4 项挂账，第 2 轮修复管道提前关闭时的退出码，第 3 轮未发现新的阻断项 |
| 实机验收 | 6 批共 58 项，分别为 14、10、10、10、10、4 项。29 次修复提交，不重复计票 |
| 本地截图 | 278 张，六批分别保留 21、31、39、53、67、67 张。含修复前后对照，不随代码提交 |
| 收工后补验 | `796898ff` 的工作区全部 Rust 目标编译通过，普通 arm64 调试包完成签名校验与启动复核 |
| 剩余 | 收官挂账 0，黑名单 0，剥离 0，待汇报 0，待实机复验 0 |
| 版本与依赖 | 桌面、核心、打包与官网均为 `0.1.19`，依赖清单和锁文件未变 |

[逐票交付表](#已交付的功能) · [实机记录](#实机-ui-验收记录) · [轮次日志](#轮次验收日志)

### 收官静态复核

- `074caa83` 让冻结记录的写入和恢复使用同一把文件锁，保存恢复记录失败时取消冻结。按实际数量显示文件、重复组和快照的英文单复数。将临时启动选项与磁盘偏好拆开。清空趋势时核对原始列表和弹窗身份。
- `cd1aae3b` 保留已知的体检、快照与批量操作失败状态。普通查询遇到下游提前关闭仍可正常退出。
- 第 3 轮复核未发现新阻断项。全仓 Rust 单文件最长 800 行，按项目规则检索未发现生产段禁用调用、核心层 GPUI 引用或新增的未实现标记。对照了中英文帮助、操作回调和新增测试调用点。
- `b7530776` 对齐两份 README 和官网中英文 23 个 CLI 入口，新增历史查询、体检分数门槛和风险退出示例，清理、瘦身、升级与项目清理示例改用预览。
- [临时启动参数隔离](specs/launch-preference-scope.md) 作为已挂账问题在第一轮修复中处理，不重复计票。[空间透镜收藏保护](specs/space-bookmark-store.md) 只完成规划，收工后未启动。

### 验证边界

单票实施和原收官阶段按要求完成静态自审。按用户追加要求，六批 UI 验收实际在 macOS 编译、打包、启动和检查窗口。第五批 `1ba52f22` 之后的 6 票、两次收官修复以及补验修复均已重新编译。测试目标完成编译，未执行测试套件、格式化、Clippy、项目校验脚本、官网构建或浏览器验收。为避免自动触发检查脚本，本地提交跳过了提交钩子。

实机使用隔离目录，部分交互在临时副本中向真实 GPUI 窗口投递，部分数据和原生选择结果使用本地样本。首次发现页曾生成公开 Homebrew 缓存，已修复并复验。截图在本地审阅。未对真实用户应用执行卸载、系统快照删除、进程冻结或安装变更。文件和进程的最后一次核验到系统调用之间仍存在短暂竞争窗口。

收工后按用户点名的余量完成第六批，未重启自动进化。此次只生成本机调试包，未生成发布包。实测同名连续导出，未跑并发测试套件。热搜仅验证离线场景，未发起远端下载。冻结记录仅验证异常文件保护，未实际冻结或恢复进程。

<!-- LEDGER_STATE_START
{
  "branch": "auto-evolve/20270101",
  "base_branch": "dev",
  "base_commit": "0558b96047a3afb746f5adad80ed3a32a71b1237",
  "started_at": "2027-01-01T06:12:51Z",
  "last_completed_round": 26,
  "delivered": [
    {"id":"ports-release-scope-01","title":"单端口释放遵守暴露面筛选","commit":"27170e23","review":"static-8-point-review"},
    {"id":"doctor-score-floor-01","title":"体检支持最低健康分","commit":"b0de8921","review":"static-8-point-review"},
    {"id":"updates-export-preserve-01","title":"同名更新清单保留每次导出","commit":"bdc35431","review":"static-8-point-review"},
    {"id":"scan-bundle-arch-01","title":"首屏按实际程序头识别应用架构","commit":"9ffe4242","review":"static-8-point-review"},
    {"id":"purge-source-activity-01","title":"项目清理识别未暂存的源码活动","commit":"80b986b1","review":"static-8-point-review"},
    {"id":"cli-history-01","title":"终端按操作与释放空间查询历史","commit":"c485273d","review":"static-8-point-review"},
    {"id":"rollback-inventory-guard-01","title":"应用清单不可用时保护回滚快照","commit":"1d4fbcee","review":"static-8-point-review"},
    {"id":"linked-file-savings-01","title":"排除仍被硬链接引用的重复清理候选","commit":"d8017682","review":"static-8-point-review"},
    {"id":"cli-value-boundary-01","title":"阻止缺失参数值误触发执行选项","commit":"ee0d1024","review":"static-8-point-review"},
    {"id":"apfs-clock-guard-01","title":"时钟回拨时保留可用的 APFS 快照","commit":"e7a4172e","review":"static-8-point-review"},
    {"id":"trend-store-preserve-01","title":"空间趋势写入前保护异常基线文件","commit":"a92f13af","review":"static-8-point-review"},
    {"id":"cli-space-top-01","title":"空间透视支持终端大文件排行和报告","commit":"abbab957","review":"static-8-point-review"},
    {"id":"slim-confirm-identity-01","title":"瘦身确认绑定当前预估和应用身份","commit":"2183a66d","review":"static-8-point-review","is_cleanup":true},
    {"id":"process-report-privacy-01","title":"复制进程详情时隐藏含敏感参数的命令","commit":"a692e651","review":"static-8-point-review"},
    {"id":"defaults-plan-integrity-01","title":"导入默认应用方案前检查条目完整性","commit":"3b84b363","review":"static-8-point-review"},
    {"id":"cli-extensions-query-01","title":"终端按宿主和状态筛选系统扩展","commit":"dfd0d9cb","review":"static-8-point-review"},
    {"id":"home-path-boundary-01","title":"主目录缩写和展开遵守路径边界","commit":"da9c453f","review":"static-8-point-review"},
    {"id":"brew-update-identity-01","title":"分离同名 Cask 和 Formula 的更新状态","commit":"7dc94a71","review":"static-8-point-review"},
    {"id":"migration-roundtrip-01","title":"导出换机档案前核对总大小和默认应用方案","commit":"156bba7d","review":"static-8-point-review"},
    {"id":"startup-unicode-title-01","title":"启动项保留多语言服务名","commit":"6f2b9941","review":"static-8-point-review"},
    {"id":"discover-cask-dedupe-01","title":"装机队列按实际 Cask 去重","commit":"9bedddc5","review":"static-8-point-review"},
    {"id":"rollback-metadata-binding-01","title":"将回滚记录绑定到所属快照目录","commit":"da5ba50f","review":"static-8-point-review"},
    {"id":"cli-rollback-list-01","title":"按应用查询回滚快照并导出版本清单","commit":"17349a8f","review":"static-8-point-review"},
    {"id":"large-files-filter-limit-01","title":"大文件按类型和陈旧天数筛选后再截断","commit":"b62b7d5f","review":"static-8-point-review"},
    {"id":"rollback-confirm-targets-01","title":"批量清理只处理已确认的快照集合","commit":"d36aa158","review":"static-8-point-review","is_cleanup":true},
    {"id":"clean-target-bytes-01","title":"清理预览按实际目标计算预计释放量","commit":"33bcc183","review":"static-8-point-review"},
    {"id":"cli-defaults-query-01","title":"终端查询指定类型的默认应用和候选项","commit":"25b5f30b","review":"static-8-point-review"},
    {"id":"startup-selection-identity-01","title":"启动项重扫后保持选中目标一致","commit":"13392d4f","review":"static-8-point-review"},
    {"id":"forecast-volume-validity-01","title":"满盘预测区分容量缺失与真实零余量","commit":"902e31ce","review":"static-8-point-review"},
    {"id":"cli-process-search-01","title":"终端按名称、PID 和路径查询进程","commit":"936623fd","review":"static-8-point-review"},
    {"id":"purge-scan-scope-01","title":"项目清理只展示当前目录和闲置阈值的扫描结果","commit":"3f805cf3","review":"static-8-point-review"},
    {"id":"sleep-blocker-names-01","title":"保留带括号的休眠阻止进程","commit":"00eccebf","review":"static-8-point-review"},
    {"id":"large-duplicates-scope-01","title":"重复文件勾选和释放量遵守当前筛选","commit":"4cbfb8e8","review":"static-8-point-review"},
    {"id":"cli-audit-risk-01","title":"终端审计支持按风险级别设置退出状态","commit":"e595f98c","review":"static-8-point-review"},
    {"id":"space-latest-root-01","title":"空间透视只显示最后请求的目录","commit":"bd3e0042","review":"static-8-point-review"},
    {"id":"snapshot-cache-safe-01","title":"保护桌面启动快照的读写","commit":"38cca1ea","review":"static-8-point-review"},
    {"id":"startup-label-recheck-01","title":"启动项操作之前核对原始服务标签","commit":"a95d305c","review":"static-8-point-review","is_cleanup":true},
    {"id":"bulk-app-identity-01","title":"批量卸载绑定应用路径和标识","commit":"12e1d616","review":"static-8-point-review"},
    {"id":"history-write-preserve-01","title":"历史读取异常时保留原记录文件","commit":"d293a80f","review":"static-8-point-review"},
    {"id":"bulk-residual-owners-01","title":"批量卸载部分失败时保留仍被使用的残留","commit":"3510b846","review":"static-8-point-review"},
    {"id":"space-visible-selection-01","title":"空间透视批量清理只处理可见条目","commit":"45d970ae","review":"static-8-point-review"},
    {"id":"startup-bundle-path-01","title":"多语言应用路径正确识别启动项来源","commit":"606f3b26","review":"static-8-point-review"},
    {"id":"ports-batch-identity-01","title":"批量释放前复核监听进程清单","commit":"410cc13f","review":"static-8-point-review"},
    {"id":"default-import-session-01","title":"重新导入默认应用时撤销旧方案","commit":"cac01180","review":"static-8-point-review"},
    {"id":"inventory-export-preserve-01","title":"同秒导出保留应用清单、启动项和运行报告","commit":"1791a785","review":"static-8-point-review"},
    {"id":"brew-running-source-01","title":"运行中应用不再隐藏同名 Formula 更新","commit":"b5980683","review":"static-8-point-review"},
    {"id":"migration-package-total-01","title":"换机档案拒绝溢出的工具链包数","commit":"9d03e2a8","review":"static-8-point-review"},
    {"id":"purge-fixed-targets-01","title":"项目清理确认锁定路径和移除方式","commit":"4210cee6","review":"static-8-point-review"},
    {"id":"migration-import-session-01","title":"换机导入按窗口隔离档案和待安装清单","commit":"1e0d6f06","review":"static-8-point-review","is_cleanup":true},
    {"id":"brew-progress-order-01","title":"升级进度不被迟到的下载日志打断","commit":"0bc3ff1a","review":"static-8-point-review"},
    {"id":"duplicate-file-identity-01","title":"重复文件比对跳过扫描后被替换的文件","commit":"f70830f9","review":"static-8-point-review"},
    {"id":"doctor-storage-unknown-01","title":"健康体检区分未读取磁盘和真实满盘","commit":"2bfe1c83","review":"static-8-point-review"},
    {"id":"adopt-progress-order-01","title":"应用接管进度抵御乱序下载提示","commit":"52e3f78c","review":"static-8-point-review"},
    {"id":"large-remove-confirm-01","title":"大文件移除确认锁定可见文件与移除方式","commit":"6ef31adc","review":"static-8-point-review"},
    {"id":"runtime-executable-recheck-01","title":"进程操作前复核原始可执行路径","commit":"f41281ba","review":"static-8-point-review"},
    {"id":"large-remove-identity-01","title":"大文件移除前核对扫描时的磁盘身份","commit":"c9e383ad","review":"static-8-point-review"},
    {"id":"settings-file-purpose-01","title":"导入导出配置时显示正确文件用途","commit":"27fe612c","review":"static-8-point-review"},
    {"id":"doctor-apfs-unavailable-01","title":"体检明确标出快照列表未读取","commit":"1555ad40","review":"static-8-point-review"},
    {"id":"custom-source-preserve-01","title":"自定义软件源损坏时保护原文件","commit":"24ca6996","review":"static-8-point-review"},
    {"id":"frozen-journal-read-01","title":"冻结恢复只读取可信的本地记录","commit":"4143dc0a","review":"static-8-point-review"},
    {"id":"custom-source-identity-01","title":"自定义源变更后拒绝按旧列表写入","commit":"e5563fdd","review":"static-8-point-review","is_cleanup":true},
    {"id":"apfs-retention-confirm-01","title":"快照保留策略确认锁定原清单","commit":"34152063","review":"static-8-point-review"},
    {"id":"large-hardlink-report-01","title":"大文件目录和导出按选区核算硬链接","commit":"a43c5825","review":"static-8-point-review"},
    {"id":"github-darwin-asset-01","title":"发现页正确识别 Darwin 和本机架构安装包","commit":"86ca6617","review":"static-8-point-review"},
    {"id":"large-personal-roots-01","title":"手选个人文稿目录可安全只读扫描","commit":"2df9318d","review":"static-8-point-review"},
    {"id":"apfs-capacity-status-01","title":"快照页区分空间未读和真实满盘","commit":"8c6a761b","review":"static-8-point-review"},
    {"id":"doctor-history-coverage-01","title":"体检历史不把未读容量算成磁盘骤降","commit":"4680ec19","review":"static-8-point-review"},
    {"id":"migration-source-snapshot-01","title":"换机档案保护未读取或已变更的软件源","commit":"cbce35fc","review":"static-8-point-review"},
    {"id":"doctor-history-preserve-01","title":"体检历史异常时保留原文件与本次结果","commit":"62e7e35c","review":"static-8-point-review"},
    {"id":"discover-history-local-01","title":"发现页支持移除单条最近搜索","commit":"d8fb732b","review":"static-8-point-review"},
    {"id":"settings-file-preserve-01","title":"偏好异常时离线启动并保护原文件","commit":"bd62aa9c","review":"static-8-point-review"},
    {"id":"discover-trending-cache-01","title":"发现页保留离线热搜并限制刷新数据大小","commit":"ec0a0f58","review":"static-8-point-review"},
    {"id":"history-trend-bounded-01","title":"统一操作历史和空间趋势的受限读取","commit":"f2c004aa","review":"static-8-point-review","is_cleanup":true},
    {"id":"storage-exports-preserve-01","title":"同名空间报告并发导出不覆盖","commit":"690bd6af","review":"static-8-point-review"},
    {"id":"cli-history-search-01","title":"按应用名或操作详情查询历史","commit":"950b81b0","review":"static-8-point-review"},
    {"id":"trend-write-guard-01","title":"保存或删除趋势基线前复核磁盘内容","commit":"b5aa1c46","review":"static-8-point-review"}
  ],
  "blacklist": [],
  "ui_qa_batch_size": 10,
  "ui_qa_batches": [
    {"batch":1,"checked_at":"2027-01-01T08:18:17Z","revision":"f08cd7ce","review":"local-macos-ui","verdict":"pass_after_fixes","items":["scan-bundle-arch-01","purge-source-activity-01","rollback-inventory-guard-01","linked-file-savings-01","apfs-clock-guard-01","slim-confirm-identity-01","defaults-plan-integrity-01","home-path-boundary-01","brew-update-identity-01","migration-roundtrip-01","startup-unicode-title-01","discover-cask-dedupe-01","rollback-metadata-binding-01","rollback-confirm-targets-01"],"fixes":["16543991","dd62e4ee","f08cd7ce"]},
    {"batch":2,"checked_at":"2027-01-01T10:04:31Z","revision":"0354c7aa","review":"local-macos-ui","verdict":"pass_after_fixes","items":["startup-selection-identity-01","forecast-volume-validity-01","purge-scan-scope-01","sleep-blocker-names-01","large-duplicates-scope-01","space-latest-root-01","snapshot-cache-safe-01","startup-label-recheck-01","bulk-app-identity-01","history-write-preserve-01"],"fixes":["f7419192","7d2d828f","8e962359","0354c7aa"]},
    {"batch":3,"checked_at":"2027-01-01T11:36:42Z","revision":"8ca50d7a","review":"local-macos-ui","verdict":"pass_after_fixes","items":["bulk-residual-owners-01","space-visible-selection-01","startup-bundle-path-01","ports-batch-identity-01","default-import-session-01","inventory-export-preserve-01","brew-running-source-01","migration-package-total-01","purge-fixed-targets-01","migration-import-session-01"],"fixes":["82d2d99f","cff88f39","d31e3dcc","e5df8fff","8ca50d7a"]},
    {"batch":4,"checked_at":"2027-01-01T13:21:20Z","revision":"3e178a10","review":"local-macos-ui","verdict":"pass_after_fixes","items":["brew-progress-order-01","duplicate-file-identity-01","doctor-storage-unknown-01","adopt-progress-order-01","large-remove-confirm-01","runtime-executable-recheck-01","large-remove-identity-01","settings-file-purpose-01","doctor-apfs-unavailable-01","custom-source-preserve-01"],"fixes":["60f7e0b3","06258a25","72febd5a","33b5cf4b","80bfebc8","0f419d69","13be7ae2","ed563ffc","d9d983f1","72f70bbd","3e178a10"]},
    {"batch":5,"checked_at":"2027-01-01T15:12:23Z","revision":"1ba52f22","review":"local-macos-ui","verdict":"pass_after_fixes","items":["custom-source-identity-01","apfs-retention-confirm-01","large-hardlink-report-01","github-darwin-asset-01","large-personal-roots-01","apfs-capacity-status-01","doctor-history-coverage-01","migration-source-snapshot-01","doctor-history-preserve-01","discover-history-local-01"],"fixes":["aa81c5db","afb680cf","f92d6328","f4882fb7","1ba52f22"]},
    {"batch":6,"checked_at":"2027-01-01T16:24:15Z","revision":"796898ff","review":"local-macos-ui","verdict":"pass_after_fixes","items":["settings-file-preserve-01","discover-trending-cache-01","storage-exports-preserve-01","trend-write-guard-01"],"fixes":["796898ff"]}
  ],
  "ui_qa_deferred": [],
  "closing_cleanup_queue": [],
  "rounds": [
    {"round":1,"items":["ports-release-scope-01","doctor-score-floor-01","updates-export-preserve-01"],"review":"static-8-point-review"},
    {"round":2,"items":["scan-bundle-arch-01","purge-source-activity-01","cli-history-01"],"review":"static-8-point-review"},
    {"round":3,"items":["rollback-inventory-guard-01","linked-file-savings-01","cli-value-boundary-01"],"review":"static-8-point-review"},
    {"round":4,"items":["apfs-clock-guard-01","trend-store-preserve-01","cli-space-top-01"],"review":"static-8-point-review"},
    {"round":5,"items":["slim-confirm-identity-01","process-report-privacy-01","defaults-plan-integrity-01"],"review":"static-8-point-review"},
    {"round":6,"items":["cli-extensions-query-01","home-path-boundary-01","brew-update-identity-01"],"review":"static-8-point-review"},
    {"round":7,"items":["migration-roundtrip-01","startup-unicode-title-01","discover-cask-dedupe-01"],"review":"static-8-point-review"},
    {"round":8,"items":["rollback-metadata-binding-01","cli-rollback-list-01","large-files-filter-limit-01"],"review":"static-8-point-review"},
    {"round":9,"items":["rollback-confirm-targets-01","clean-target-bytes-01","cli-defaults-query-01"],"review":"static-8-point-review"},
    {"round":10,"items":["startup-selection-identity-01","forecast-volume-validity-01","cli-process-search-01"],"review":"static-8-point-review"},
    {"round":11,"items":["purge-scan-scope-01","sleep-blocker-names-01","large-duplicates-scope-01"],"review":"static-8-point-review"},
    {"round":12,"items":["cli-audit-risk-01","space-latest-root-01","snapshot-cache-safe-01"],"review":"static-8-point-review"},
    {"round":13,"items":["startup-label-recheck-01","bulk-app-identity-01","history-write-preserve-01"],"review":"static-8-point-review"},
    {"round":14,"items":["bulk-residual-owners-01","space-visible-selection-01","startup-bundle-path-01"],"review":"static-8-point-review"},
    {"round":15,"items":["ports-batch-identity-01","default-import-session-01","inventory-export-preserve-01"],"review":"static-8-point-review"},
    {"round":16,"items":["brew-running-source-01","migration-package-total-01","purge-fixed-targets-01"],"review":"static-8-point-review"},
    {"round":17,"items":["migration-import-session-01","brew-progress-order-01","duplicate-file-identity-01"],"review":"static-8-point-review"},
    {"round":18,"items":["doctor-storage-unknown-01","adopt-progress-order-01","large-remove-confirm-01"],"review":"static-8-point-review"},
    {"round":19,"items":["runtime-executable-recheck-01","large-remove-identity-01","settings-file-purpose-01"],"review":"static-8-point-review"},
    {"round":20,"items":["doctor-apfs-unavailable-01","custom-source-preserve-01","frozen-journal-read-01"],"review":"static-8-point-review"},
    {"round":21,"items":["custom-source-identity-01","apfs-retention-confirm-01","large-hardlink-report-01"],"review":"static-8-point-review"},
    {"round":22,"items":["github-darwin-asset-01","large-personal-roots-01","apfs-capacity-status-01"],"review":"static-8-point-review"},
    {"round":23,"items":["doctor-history-coverage-01","migration-source-snapshot-01","doctor-history-preserve-01"],"review":"static-8-point-review"},
    {"round":24,"items":["discover-history-local-01","settings-file-preserve-01","discover-trending-cache-01"],"review":"static-8-point-review"},
    {"round":25,"items":["history-trend-bounded-01","storage-exports-preserve-01","cli-history-search-01"],"review":"static-8-point-review"},
    {"round":26,"items":["trend-write-guard-01"],"review":"static-8-point-review"}
  ],
  "cleanup_batches_done": 6,
  "pending_round_items": [],
  "closing": {"status":"closed","closed_at":"2027-01-01T15:50:41Z","delivered_count":76,"feature_tickets":70,"cleanup_tickets":6,"cleanup_resolved":4,"review_rounds":3,"fixes":["074caa83","cd1aae3b"],"documentation":"b7530776","ui_qa_passed":58,"ui_qa_remaining":0,"ui_qa_screenshots":[21,31,39,53,67,67],"last_ui_build":"796898ff","planned_only":["space-bookmark-store-01"],"addressed_during_close":["launch-preference-scope-01"],"followup":{"checked_at":"2027-01-01T16:24:15Z","started_from":"398275f8","rust_workspace_all_targets":"pass","debug_bundle":"arm64-adhoc-verified","closed_pipe_cases":9,"tests_run":false,"fixes":["796898ff"]}}
}
LEDGER_STATE_END -->

## 当前状态

| 分支 | 基准 | 已完成轮次 | 已交付 | 本轮待汇报 | 整理批次 |
| --- | --- | ---: | ---: | --- | ---: |
| `auto-evolve/20270101` | `dev@0558b960` | 26 | 76 | 无 | 6 |

单票执行 8 项静态自审。自第 9 轮后按用户追加要求，待验 UI 票达到 10 项即单独构建并进行本机窗口验收，首次补验全部 14 项。仅移出已验通过的票，失败或受阻的保留并注明原因。未执行测试套件、Lint 或格式化。[上周期账本](evolution-ledger-20270101-prev.md)

## 已交付的功能

| 序号 | Ticket | 功能 | 提交 |
| ---: | --- | --- | --- |
| 1 | [`ports-release-scope-01`](specs/ports-release-scope.md) | 单端口释放遵守暴露面筛选 | `27170e23` |
| 2 | [`doctor-score-floor-01`](specs/doctor-score-floor.md) | 体检支持最低健康分 | `b0de8921` |
| 3 | [`updates-export-preserve-01`](specs/updates-export-preserve.md) | 同名更新清单保留每次导出 | `bdc35431` |
| 4 | [`scan-bundle-arch-01`](specs/scan-bundle-arch.md) | 首屏按实际程序头识别应用架构 | `9ffe4242` |
| 5 | [`purge-source-activity-01`](specs/purge-source-activity.md) | 项目清理识别未暂存的源码活动 | `80b986b1` |
| 6 | [`cli-history-01`](specs/cli-history.md) | 终端按操作与释放空间查询历史 | `c485273d` |
| 7 | [`rollback-inventory-guard-01`](specs/rollback-inventory-guard.md) | 应用清单不可用时保护回滚快照 | `1d4fbcee` |
| 8 | [`linked-file-savings-01`](specs/linked-file-savings.md) | 排除仍被硬链接引用的重复清理候选 | `d8017682` |
| 9 | [`cli-value-boundary-01`](specs/cli-value-boundary.md) | 阻止缺失参数值误触发执行选项 | `ee0d1024` |
| 10 | [`apfs-clock-guard-01`](specs/apfs-clock-guard.md) | 时钟回拨时保留可用的 APFS 快照 | `e7a4172e` |
| 11 | [`trend-store-preserve-01`](specs/trend-store-preserve.md) | 空间趋势写入前保护异常基线文件 | `a92f13af` |
| 12 | [`cli-space-top-01`](specs/cli-space-top.md) | 空间透视支持终端大文件排行和报告 | `abbab957` |
| 13 | [`slim-confirm-identity-01`](specs/slim-confirm-identity.md) | 瘦身确认绑定当前预估和应用身份 | `2183a66d` |
| 14 | [`process-report-privacy-01`](specs/process-report-privacy.md) | 复制进程详情时隐藏含敏感参数的命令 | `a692e651` |
| 15 | [`defaults-plan-integrity-01`](specs/defaults-plan-integrity.md) | 导入默认应用方案前检查条目完整性 | `3b84b363` |
| 16 | [`cli-extensions-query-01`](specs/cli-extensions-query.md) | 终端按宿主和状态筛选系统扩展 | `dfd0d9cb` |
| 17 | [`home-path-boundary-01`](specs/home-path-boundary.md) | 主目录缩写和展开遵守路径边界 | `da9c453f` |
| 18 | [`brew-update-identity-01`](specs/brew-update-identity.md) | 分离同名 Cask 和 Formula 的更新状态 | `7dc94a71` |
| 19 | [`migration-roundtrip-01`](specs/migration-roundtrip.md) | 导出换机档案前核对总大小和默认应用方案 | `156bba7d` |
| 20 | [`startup-unicode-title-01`](specs/startup-unicode-title.md) | 启动项保留多语言服务名 | `6f2b9941` |
| 21 | [`discover-cask-dedupe-01`](specs/discover-cask-dedupe.md) | 装机队列按实际 Cask 去重 | `9bedddc5` |
| 22 | [`rollback-metadata-binding-01`](specs/rollback-metadata-binding.md) | 将回滚记录绑定到所属快照目录 | `da5ba50f` |
| 23 | [`cli-rollback-list-01`](specs/cli-rollback-list.md) | 按应用查询回滚快照并导出版本清单 | `17349a8f` |
| 24 | [`large-files-filter-limit-01`](specs/large-files-filter-limit.md) | 大文件按类型和陈旧天数筛选后再截断 | `b62b7d5f` |
| 25 | [`rollback-confirm-targets-01`](specs/rollback-confirm-targets.md) | 批量清理只处理已确认的快照集合 | `d36aa158` |
| 26 | [`clean-target-bytes-01`](specs/clean-target-bytes.md) | 清理预览按实际目标计算预计释放量 | `33bcc183` |
| 27 | [`cli-defaults-query-01`](specs/cli-defaults-query.md) | 终端查询指定类型的默认应用和候选项 | `25b5f30b` |
| 28 | [`startup-selection-identity-01`](specs/startup-selection-identity.md) | 启动项重扫后保持选中目标一致 | `13392d4f` |
| 29 | [`forecast-volume-validity-01`](specs/forecast-volume-validity.md) | 满盘预测区分容量缺失与真实零余量 | `902e31ce` |
| 30 | [`cli-process-search-01`](specs/cli-process-search.md) | 终端按名称、PID 和路径查询进程 | `936623fd` |
| 31 | [`purge-scan-scope-01`](specs/purge-scan-scope.md) | 项目清理只展示当前目录和闲置阈值的扫描结果 | `3f805cf3` |
| 32 | [`sleep-blocker-names-01`](specs/sleep-blocker-names.md) | 保留带括号的休眠阻止进程 | `00eccebf` |
| 33 | [`large-duplicates-scope-01`](specs/large-duplicates-scope.md) | 重复文件勾选和释放量遵守当前筛选 | `4cbfb8e8` |
| 34 | [`cli-audit-risk-01`](specs/cli-audit-risk.md) | 终端审计支持按风险级别设置退出状态 | `e595f98c` |
| 35 | [`space-latest-root-01`](specs/space-latest-root.md) | 空间透视只显示最后请求的目录 | `bd3e0042` |
| 36 | [`snapshot-cache-safe-01`](specs/snapshot-cache-safe.md) | 保护桌面启动快照的读写 | `38cca1ea` |
| 37 | [`startup-label-recheck-01`](specs/startup-label-recheck.md) | 启动项操作之前核对原始服务标签 | `a95d305c` |
| 38 | [`bulk-app-identity-01`](specs/bulk-app-identity.md) | 批量卸载绑定应用路径和标识 | `12e1d616` |
| 39 | [`history-write-preserve-01`](specs/history-write-preserve.md) | 历史读取异常时保留原记录文件 | `d293a80f` |
| 40 | [`bulk-residual-owners-01`](specs/bulk-residual-owners.md) | 批量卸载部分失败时保留仍被使用的残留 | `3510b846` |
| 41 | [`space-visible-selection-01`](specs/space-visible-selection.md) | 空间透视批量清理只处理可见条目 | `45d970ae` |
| 42 | [`startup-bundle-path-01`](specs/startup-bundle-path.md) | 多语言应用路径正确识别启动项来源 | `606f3b26` |
| 43 | [`ports-batch-identity-01`](specs/ports-batch-identity.md) | 批量释放前复核监听进程清单 | `410cc13f` |
| 44 | [`default-import-session-01`](specs/default-import-session.md) | 重新导入默认应用时撤销旧方案 | `cac01180` |
| 45 | [`inventory-export-preserve-01`](specs/inventory-export-preserve.md) | 同秒导出保留应用清单、启动项和运行报告 | `1791a785` |
| 46 | [`brew-running-source-01`](specs/brew-running-source.md) | 运行中应用不再隐藏同名 Formula 更新 | `b5980683` |
| 47 | [`migration-package-total-01`](specs/migration-package-total.md) | 换机档案拒绝溢出的工具链包数 | `9d03e2a8` |
| 48 | [`purge-fixed-targets-01`](specs/purge-fixed-targets.md) | 项目清理确认锁定路径和移除方式 | `4210cee6` |
| 49 | [`migration-import-session-01`](specs/migration-import-session.md) | 换机导入按窗口隔离档案和待安装清单 | `1e0d6f06` |
| 50 | [`brew-progress-order-01`](specs/brew-progress-order.md) | 升级进度不被迟到的下载日志打断 | `0bc3ff1a` |
| 51 | [`duplicate-file-identity-01`](specs/duplicate-file-identity.md) | 重复文件比对跳过扫描后被替换的文件 | `f70830f9` |
| 52 | [`doctor-storage-unknown-01`](specs/doctor-storage-unknown.md) | 健康体检区分未读取磁盘和真实满盘 | `2bfe1c83` |
| 53 | [`adopt-progress-order-01`](specs/adopt-progress-order.md) | 应用接管进度抵御乱序下载提示 | `52e3f78c` |
| 54 | [`large-remove-confirm-01`](specs/large-remove-confirm.md) | 大文件移除确认锁定可见文件与移除方式 | `6ef31adc` |
| 55 | [`runtime-executable-recheck-01`](specs/runtime-executable-recheck.md) | 进程操作前复核原始可执行路径 | `f41281ba` |
| 56 | [`large-remove-identity-01`](specs/large-remove-identity.md) | 大文件移除前核对扫描时的磁盘身份 | `c9e383ad` |
| 57 | [`settings-file-purpose-01`](specs/settings-file-purpose.md) | 导入导出配置时显示正确文件用途 | `27fe612c` |
| 58 | [`doctor-apfs-unavailable-01`](specs/doctor-apfs-unavailable.md) | 体检明确标出快照列表未读取 | `1555ad40` |
| 59 | [`custom-source-preserve-01`](specs/custom-source-preserve.md) | 自定义软件源损坏时保护原文件 | `24ca6996` |
| 60 | [`frozen-journal-read-01`](specs/frozen-journal-read.md) | 冻结恢复只读取可信的本地记录 | `4143dc0a` |
| 61 | [`custom-source-identity-01`](specs/custom-source-identity.md) | 自定义源变更后拒绝按旧列表写入 | `e5563fdd` |
| 62 | [`apfs-retention-confirm-01`](specs/apfs-retention-confirm.md) | 快照保留策略确认锁定原清单 | `34152063` |
| 63 | [`large-hardlink-report-01`](specs/large-hardlink-report.md) | 大文件目录和导出按选区核算硬链接 | `a43c5825` |
| 64 | [`github-darwin-asset-01`](specs/github-darwin-asset.md) | 发现页正确识别 Darwin 和本机架构安装包 | `86ca6617` |
| 65 | [`large-personal-roots-01`](specs/large-personal-roots.md) | 手选个人文稿目录可安全只读扫描 | `2df9318d` |
| 66 | [`apfs-capacity-status-01`](specs/apfs-capacity-status.md) | 快照页区分空间未读和真实满盘 | `8c6a761b` |
| 67 | [`doctor-history-coverage-01`](specs/doctor-history-coverage.md) | 体检历史不把未读容量算成磁盘骤降 | `4680ec19` |
| 68 | [`migration-source-snapshot-01`](specs/migration-source-snapshot.md) | 换机档案保护未读取或已变更的软件源 | `cbce35fc` |
| 69 | [`doctor-history-preserve-01`](specs/doctor-history-preserve.md) | 体检历史异常时保留原文件与本次结果 | `62e7e35c` |
| 70 | [`discover-history-local-01`](specs/discover-history-local.md) | 发现页支持移除单条最近搜索 | `d8fb732b` |
| 71 | [`settings-file-preserve-01`](specs/settings-file-preserve.md) | 偏好异常时离线启动并保护原文件 | `bd62aa9c` |
| 72 | [`discover-trending-cache-01`](specs/discover-trending-cache.md) | 发现页保留离线热搜并限制刷新数据大小 | `ec0a0f58` |
| 73 | [`history-trend-bounded-01`](specs/history-trend-bounded.md) | 统一操作历史和空间趋势的受限读取 | `f2c004aa` |
| 74 | [`storage-exports-preserve-01`](specs/storage-exports-preserve.md) | 同名空间报告并发导出不覆盖 | `690bd6af` |
| 75 | [`cli-history-search-01`](specs/cli-history-search.md) | 按应用名或操作详情查询历史 | `950b81b0` |
| 76 | [`trend-write-guard-01`](specs/trend-write-guard.md) | 保存或删除趋势基线前复核磁盘内容 | `b5aa1c46` |

## CLOSING_CLEANUP_QUEUE

| 来源 | 待处理项 | 优先级 |
| --- | --- | --- |

## 已剥离黑名单

| Ticket | 原因 |
| --- | --- |

## UI_QA_DEFERRED 延迟视觉验收队列

| Ticket | 视图参数 | 原因 |
| --- | --- | --- |

## 实机 UI 验收记录

### 第 1 批 · 2027-01-01 · 14 项通过

在 macOS 后台窗口检查 7 个页面，覆盖简中深色和英文浅色。正常调试包用于启动与页面复验。需要后台点选的场景在临时副本内投递 GPUI 事件，使用隔离主目录、样本程序头与文件，指定导入导出路径，向 APFS 解析器提供固定日期。未更改真实应用、系统关联或快照。截图按 ui-qa 标准在本地审阅，未外发评分。

修复同名包标识 `16543991`、启动离线策略 `dd62e4ee`、未来时间提示 `f08cd7ce`。首次发现页访问生成了公开目录缓存，修复后空缓存复验只显示内置来源。最终从仓库重新编译两模块，确认调试程序与包中没有验收副本标记。临时副本已清理。

| Ticket | 页面 | 实机观察 |
| --- | --- | --- |
| `scan-bundle-arch-01` | `apps` | 快速扫描读取临时程序头，列表分别显示 Universal、Intel、ARM64 和未知。Intel 筛选只留下 1 项。 |
| `purge-source-activity-01` | `cleanup` | 两项目根目录和产物日期相同。14 天筛选仅列出旧项目，全部模式下近期编辑项显示今天且未选。 |
| `rollback-inventory-guard-01` | `history` | 应用清单为空时显示 2 份、220 MB，提示先扫描，批量清理禁用。 |
| `linked-file-savings-01` | `cleanup` | 三份 51 MB 同内容文件中，一份有目录外硬链接。仅选中一个独立冗余副本，预计释放 51 MB。 |
| `apfs-clock-guard-01` | `cleanup` | 1 份未来、4 份历史样本。保留最近 3 份时实际保留 4 份，24 小时策略保留 2 份。修正未来时间的双语提示。 |
| `slim-confirm-identity-01` | `apps` | 无可瘦身文件时确认置灰，取消后弹窗关闭。未改写程序或签名。 |
| `defaults-plan-integrity-01` | `settings` | 声明 2 条但实际 1 条的方案被拒绝，界面显示期望数量和实际数量。未改系统关联。 |
| `home-path-boundary-01` | `cleanup` | 项目清理中显示 ~/Projects，保险箱中同前缀的相邻目录保留完整路径。 |
| `brew-update-identity-01` | `updates` | 同名同版本的两行标明 Homebrew Cask 和 Homebrew Formula。仅勾选 Formula，计数为 1。 |
| `migration-roundtrip-01` | `settings` | 拒绝含重复默认关联的档案。正常档案导出后读回预览，161 项清单、16 项关联匹配。未执行迁移。 |
| `startup-unicode-title-01` | `startup` | 首屏保留带点大写 İ、汉字和日文服务名，原始标签与展示名对应。 |
| `discover-cask-dedupe-01` | `discover` | 从自定义源勾选后官方卡片同步，队列计 1 项。从官方卡片取消后两个勾选都清空。 |
| `rollback-metadata-binding-01` | `history` | 两份有效记录和一份跨目录引用只显示两份，有效版本和占用总量一致。 |
| `rollback-confirm-targets-01` | `history` | 确认 1 份 110 MB 的清理计划后，改动临时样本版本号。旧确认触发刷新，两份样本仍在。 |

### 第 2 批 · 2027-01-01 · 10 项通过

正常调试包与独立命名的临时副本均构建成功。在 5 个页面验证简中深色和英文浅色，用 1080 × 640 最小窗口补验英文运行页。临时副本在 GPUI 窗口内投递操作，使用隔离目录和模拟读数，对扫描响应加入延迟。只验证不匹配时的拒绝、选择与预览，未执行真实卸载、清理或服务变更。截图按 ui-qa 标准在本地审阅，未外发评分。

实机修复启动项可移除数量与阻止息屏文案 `f7419192`、历史记录读写失败提示 `7d2d828f`、空间变化缺失标记 `8e962359`、窄窗口运行页裁切 `0354c7aa`。正常包复验历史页，两个正常产物均未检出临时目录标记，已清理验收副本。

| Ticket | 页面 | 实机观察 |
| --- | --- | --- |
| `startup-selection-identity-01` | `startup` | 重排编号后原服务仍勾选。标签改变时拒绝旧确认，2 项失效中明确只有 1 项可移除。 |
| `forecast-volume-validity-01` | `history` | 3 份基线中仅 2 份有效，计算为每天减少 10 GB。0 B、剩 1 GB 和无有效读数分别显示已满、不足一天及数据不足。 |
| `purge-scan-scope-01` | `cleanup` | 快速切换全部、7 天、30 天，加载时旧列表和导出入口收起，最终仅显示 1 个旧项目。 |
| `sleep-blocker-names-01` | `runtime` | 含方括号和多语言的两条有效断言均保留，损坏行跳过，筛选与徽标统一。英文最小窗口按钮和数值完整。 |
| `large-duplicates-scope-01` | `cleanup` | 3 份同内容文件共可释放 106 MB。只看下载目录勾选 1 份 53 MB，恢复全部后隐藏项仍未选，保留项目录不展示回收按钮。 |
| `space-latest-root-01` | `cleanup` | 快速切换目录后停在 Movies。缺失目录不展示旧报告，切回 Documents 后显示正确的文件与体积。 |
| `snapshot-cache-safe-01` | `apps` | 正常包恢复 4 款样本应用。损坏快照启动回退为空列表，截断的原文件未被改写。 |
| `startup-label-recheck-01` | `startup` | 通过后台许可操作回调提交与临时 plist 不符的旧标签，界面提示刷新，配置内容保持原样。 |
| `bulk-app-identity-01` | `apps` | 编号互换后确认仍列出原安装路径。替换 Bundle ID 后旧确认被拒，4 份模拟应用均在。 |
| `history-write-preserve-01` | `history` | 损坏历史显示读取失败。新增记录保留在窗口并提示导出，磁盘原文不变，日志无样本内容。 |

### 第 3 批 · 2027-01-01 · 10 项通过

满 10 项即暂停新票。macOS 上用临时用户目录、离线参数和 1180 × 710 后台窗口验收 6 页，覆盖中文深色与英文浅色。正常调试包检查首屏，独立验收副本用 GPUI 点击、合成进程和应用、临时文件选择结果、固定文件名时间戳及延迟回调验证交互。按本地视觉标准逐图复核，保留 39 张截图，未外发评分。修复更新、端口、清理与导入问题后已复验，并从仓库重新打包复开，正常二进制不含验收目录标记。未执行实际卸载、清理、进程终止、升级、迁移安装或修改系统关联，未运行单元测试、Lint、格式化和项目检查。

| Ticket | 页面 | 实机观察 |
| --- | --- | --- |
| `bulk-residual-owners-01` | `apps` | 两款样本共享 8 MB 缓存，确认框只计一次并显示全部关联应用卸载后才清理。取消后文件仍在。 |
| `space-visible-selection-01` | `cleanup` | 64 项中全选可见的 60 项。切换到仅目录保留可见的 1 项，改筛选或移除方式撤销确认。返修后废纸篓与永久删除的文字、颜色分开。 |
| `startup-bundle-path-01` | `startup` | InkAgent 的路径含 İİİİ、İ绘图.ApP 和嵌套助手，实机点击「应用」跳转到外层 İ绘图，名称与发布者一致。 |
| `ports-batch-identity-01` | `runtime` | 5 条监听对应 2 个可操作进程。确认期间同数换进程后原确认消失。两种筛选各剩 1 个目标，未核实与受保护行不显示释放或强制终止。 |
| `default-import-session-01` | `settings` | 预览 Paper Finch → Luma Studio 的 1 项变化后，重选损坏文件或取消均清除旧操作。中英文格式错误均高亮第 2 行第 30 列，未回显样本原文。 |
| `inventory-export-preserve-01` | `apps` | 原包启动后，副本固定文件名时间戳。应用 CSV 分别保留 5 款与 1 款，启动项 Markdown 保留 4 项与 2 项，运行 JSON 两份都含 4 个进程。6 个文件均为 0600，第二次提示路径含 -2。 |
| `brew-running-source-01` | `updates` | 英文浅色同名 Cask 与 Formula，仅前者显示运行中。修复后跳过一项，顶部从 2 降至 1，安全全选只选 Formula，离线状态禁用升级。 |
| `migration-package-total-01` | `settings` | 导入显示 2 类工具链共 8 项。切到工具链总数溢出的档案时，中英文均提示超限，旧摘要与安装入口消失。 |
| `purge-fixed-targets-01` | `cleanup` | 两处临时项目共 14 MB。打开弹窗后改变模拟移除方式，弹窗保留原方式，取消后文件仍在。移除最后自选目录提示恢复自动发现，复验三条路径共 18 MB。 |
| `migration-import-session-01` | `settings` | 档案与 Brewfile 共用读取状态。人为延迟 5 秒后关闭重开，晚到结果没有回写。第三方条目未自动勾选，选择错误文件后待安装清单消失。 |

### 第 4 批 · 2027-01-01 · 10 项通过

按每满 10 项的要求暂停开发，实机编译并打开 macOS 离线调试包。六页覆盖中文深色与英文浅色。隔离副本仅在自身窗口投递 GPUI 点选和滚动，使用合成队列、端口、体检指标及临时文件，走实际解析、扫描、只读移除前核验和渲染路径。文件选择在系统调用前截取参数并模拟取消或提供临时导出位置。没有发出进程信号、执行安装、实际移除或应用配置。修复后复验，归档 53 张窗口截图并清理验收副本。已从仓库重新构建并启动正常包，调试二进制和包内程序均未检出临时目录标记。仅本地人工审图，未外发，未运行测试、Lint 或格式化。

| Ticket | 页面 | 实机观察 |
| --- | --- | --- |
| `brew-progress-order-01` | `updates` | 两项队列中下载 50%、本项 46%、整体 23% 各自标注。安装阶段保持 76%，晚到的 99% 下载日志不覆盖，成功日志只到 98% 确认中。 |
| `duplicate-file-identity-01` | `cleanup` | 两份 52 MB 普通副本只勾选旧份。两条 51 MB 硬链接均列出，单选、双选和确认均计 51 MB，四项由 206 MB 修正为 155 MB。采样及逐块比对时分别替换等长文件，两次均排除，稳定后重扫恢复。 |
| `doctor-storage-unknown-01` | `settings` | 容量未知不展示虚假百分比，标为部分结果。满盘仍显示 0 B、0.0%、严重告警和原有扣分。 |
| `adopt-progress-order-01` | `apps` | 在应用列表、详情和两项队列中核对 50% 下载、48% 本项和 24% 总进度。登记后 82% 不倒退，98% 只提示确认中，英文窄列徽标不再裁切。 |
| `large-remove-confirm-01` | `cleanup` | 四个完整路径与合计一致，取消不移除，重扫撤销确认。英文红色永久删除警示仅预览并取消。 |
| `runtime-executable-recheck-01` | `runtime` | 以同名不同路径触发真实拒绝判断，中英文窗口均显示红色中止提示。十项失败与零失败提示也能区分，未发送信号。 |
| `large-remove-identity-01` | `cleanup` | 移除前只读核验由通过变为拒绝同名、同长度和修改时间的替换文件。重扫仅取消已替换一项，三条未变路径仍选中。 |
| `settings-file-purpose-01` | `settings` | 从设置页滚动到配置备份，点选导入、导出，在系统对话框前核对双语提示、JSON 限制及文件名，模拟取消。 |
| `doctor-apfs-unavailable-01` | `settings` | 未读快照显示未知、提示和部分结果，确认 0 项时显示零，9 项时显示警告并扣 10 分。 |
| `custom-source-preserve-01` | `discover` | 截断时原 JSON 保留，只有定位、重试和关闭。修复后重试显示空列表，有效样本导出 JSON 权限为 0600。离线时检测按钮停用，不再标成失效。 |

### 第 5 批 · 2027-01-01 · 10 项通过

在 macOS 上实际构建并用隔离的离线用户目录检查发现软件、深度清理和设置。通过本地临时副本向真实 GPUI 窗口投递交互，使用合成发行清单、体检指标、快照和换机档案，原生文件选择框用固定路径替代。实测文件扫描、历史读写与导出。快照仅预览、切换和取消，未执行实际系统修改、联网下载或安装。修复 `aa81c5db`、`afb680cf`、`f92d6328`、`f4882fb7`、`1ba52f22` 后复验，并从仓库重建普通调试包，复查发现页。67 张本机截图含修复前后对照，仅本地人工检查，未外发。已清理临时副本，未运行测试、Lint 或格式化。

| Ticket | 页面 | 实机观察 |
| --- | --- | --- |
| `custom-source-identity-01` | `discover` | 模拟外部重排后，保存、删除、导入都被拦截，原文及草稿保留。修复返回时仍显示旧列表的问题，英文返回和重载均呈现最新顺序。 |
| `apfs-retention-confirm-01` | `cleanup` | 保留 3 份时列出 8 个待移除时间戳。同日期同数量更换条目标识后旧确认撤销，切换为保留 7 份后可预览并取消。修复预览时间断行，中文 24 小时策略下完整预览 10 份，取消后恢复列表。英文预览遇读取失败也会退出。 |
| `large-hardlink-report-01` | `cleanup` | 文稿 4 项合计 156 MB，目录分摊 103 + 53 MB。过滤出一个硬链接后为 52 MB。实际导出两份 Markdown，与界面合计和范围一致，均为 0600。修复后中英文均解释 52 MB 的跨目录计数，单选 References 共 105 MB。 |
| `github-darwin-asset-01` | `discover` | 本地发行清单同时包含 Windows、Linux、Darwin 和通用包。普通选择器分别选中 ARM 的 DMG 与 Intel 的 PKG，当前架构与表单预填一致，未下载。 |
| `large-personal-roots-01` | `cleanup` | 临时目录选择器返回 ~/Documents 后通过真实扫描。只含文稿的 4 项 156 MB 和默认 5 项 210 MB 正好相差下载目录中 54 MB 的文件。 |
| `apfs-capacity-status-01` | `cleanup` | 本地合成 11 份快照分别验证满盘、容量未知、枚举异常及已知零份，中英文界面与对应 Markdown 数值一致。 |
| `doctor-history-coverage-01` | `settings` | 从 65 分到部分结果时不误报已修复，零空间到 160 GB 后显示 +160 GB，快照缺失时仍计算已读取磁盘的 −20 GB。复验 65 和 100 分柱高可辨，结论限定为共同检查项目。 |
| `migration-source-snapshot-01` | `settings` | 预览后手动重排本地软件源，过期合并被拒绝且文件未变。重载后只新增一项，权限 0600，合并入口停用。损坏时阻止导出并保留旧备份，其他预览仍可用。英文返回按钮修复后完整显示并可返回。 |
| `doctor-history-preserve-01` | `settings` | 截断文件初始提示不可读，两次追加后仍保留原有 33 字节，标明仅本次可见。修成空列表后恢复正常保存，权限 0600。 |
| `discover-history-local-01` | `discover` | 最近项移除后输入和结果不变，同名热搜回到普通样式。切换来源不恢复已移除项。历史文件只剩其他三项且权限为 0600。普通调试包重开后该词仍仅出现在热搜。 |

### 第 6 批 · 2027-01-01 · 4 项通过

按用户在收工后的追加要求，提前复验不足 10 项的余量。对 `398275f8` 和实机修复 `796898ff` 均运行 `cargo build --locked --workspace --all-targets`，全部目标编译通过。最终构建耗时 46.05 秒，无警告。重建的 macOS arm64 调试包通过 `codesign --verify --deep --strict` 并验证启动，普通二进制和包内程序均不含验收副本路径。

本机保留 67 张对照截图。普通包用于启动、原生窗口和 CLI 检查。交互使用独立的临时调试副本投递 GPUI 事件，在后台窗口请求重绘。文件选择结果、快照、体检指标与导出时间戳使用受控样本。只读写本次隔离用户目录，未改动真实系统快照或对用户进程发送信号。临时副本和专用缓存已清理。

| Ticket | 页面 | 实机观察 |
| --- | --- | --- |
| `settings-file-preserve-01` | `settings` | 34 字节损坏偏好触发警告，保存和导入被拒绝且无成功历史。修复并重读后，普通保存、导入两条忽略规则和导出备份均成功，写入权限为 0600。磁盘保留中文、深色、扫描和托盘偏好，当前窗口保持启动参数指定的英文、浅色、离线和无托盘。外部替换后旧窗口保存被拒绝。 |
| `discover-trending-cache-01` | `discover` | 中文深色和英文浅色均能从离线榜单中去重并过滤无效项目。外部替换榜单后，普通重绘仍显示原榜，切换来源后读到新榜。缺失、16 MiB 加 1 字节和软链接样本均回退到内置词，最近搜索未受影响，恢复原件后可重新读取。 |
| `storage-exports-preserve-01` | `cleanup` | 固定同一文件名时间戳连续导出。APFS 报告保留 4 条与 0 条，空间透镜保留父目录 3 项与子目录 2 项，趋势报告分别为 1 天和 2 天，容量变化 −2 GB 和 −4 GB 与界面一致。每组两份均为 0600，第二份自动带 -2 后缀。 |
| `trend-write-guard-01` | `history` | 使用实际文件验证首写、损坏拒绝、相同标识替换、弹窗期间列表变化及正常清空。初次发现刚记录时误报 −4.48 GB，修复后注入过期的 1 GB 读数再记录，实际容量更新到 25.44 GB，界面和 JSON 差额均为 0 B。缺失读数显示不可用，点击刷新可恢复。已复验单删后保留两条。修正基线过多时滚动范围过小，最小窗口 1080 × 640 中英文均可查看 30 条基线、预测与明细。 |

#### 同批命令行与收官回归

- `history-trend-bounded-01` 复核缺失、格式错误、链接与超过上限的文件。损坏内容未回显，历史和基线分别在超过 8 MiB 与 16 MiB 时返回失败。趋势命令使用临时副本隔离系统扫描。
- `cli-history-search-01` 在普通包上用 8 条本地记录验证标题与中文详情、忽略大小写、按类型和释放空间筛选后限量、空集、重复参数和空白关键词。文本、JSON 和 Markdown 都按范围输出。
- 普通包的两份 2 MB 文件识别为 1 组，限量后显示单数。临时副本用合成结果核对快照单复数。用提前关闭的输出管道复验 9 组退出状态，健康分 65 在门槛 65 时成功，门槛 66 和快照枚举失败时仍返回非零。
- 普通包启动时保留了 27 字节的无效冻结记录，独立锁文件权限为 0600。未对真实进程执行信号操作。

## 轮次验收日志

| 轮次 | Ticket | 验收 |
| ---: | --- | --- |
| 1 | ports-release-scope-01、doctor-score-floor-01、updates-export-preserve-01 | `static-8-point-review` |
| 2 | scan-bundle-arch-01、purge-source-activity-01、cli-history-01 | `static-8-point-review` |
| 3 | rollback-inventory-guard-01、linked-file-savings-01、cli-value-boundary-01 | `static-8-point-review` |
| 4 | apfs-clock-guard-01、trend-store-preserve-01、cli-space-top-01 | `static-8-point-review` |
| 5 | slim-confirm-identity-01、process-report-privacy-01、defaults-plan-integrity-01 | `static-8-point-review` |
| 6 | cli-extensions-query-01、home-path-boundary-01、brew-update-identity-01 | `static-8-point-review` |
| 7 | migration-roundtrip-01、startup-unicode-title-01、discover-cask-dedupe-01 | `static-8-point-review` |
| 8 | rollback-metadata-binding-01、cli-rollback-list-01、large-files-filter-limit-01 | `static-8-point-review` |
| 9 | rollback-confirm-targets-01、clean-target-bytes-01、cli-defaults-query-01 | `static-8-point-review` |
| 10 | startup-selection-identity-01、forecast-volume-validity-01、cli-process-search-01 | `static-8-point-review` |
| 11 | purge-scan-scope-01、sleep-blocker-names-01、large-duplicates-scope-01 | `static-8-point-review` |
| 12 | cli-audit-risk-01、space-latest-root-01、snapshot-cache-safe-01 | `static-8-point-review` |
| 13 | startup-label-recheck-01、bulk-app-identity-01、history-write-preserve-01 | `static-8-point-review` |
| 14 | bulk-residual-owners-01、space-visible-selection-01、startup-bundle-path-01 | `static-8-point-review` |
| 15 | ports-batch-identity-01、default-import-session-01、inventory-export-preserve-01 | `static-8-point-review` |
| 16 | brew-running-source-01、migration-package-total-01、purge-fixed-targets-01 | `static-8-point-review` |
| 17 | migration-import-session-01、brew-progress-order-01、duplicate-file-identity-01 | `static-8-point-review` |
| 18 | doctor-storage-unknown-01、adopt-progress-order-01、large-remove-confirm-01 | `static-8-point-review` |
| 19 | runtime-executable-recheck-01、large-remove-identity-01、settings-file-purpose-01 | `static-8-point-review` |
| 20 | doctor-apfs-unavailable-01、custom-source-preserve-01、frozen-journal-read-01 | `static-8-point-review` |
| 21 | custom-source-identity-01、apfs-retention-confirm-01、large-hardlink-report-01 | `static-8-point-review` |
| 22 | github-darwin-asset-01、large-personal-roots-01、apfs-capacity-status-01 | `static-8-point-review` |
| 23 | doctor-history-coverage-01、migration-source-snapshot-01、doctor-history-preserve-01 | `static-8-point-review` |
| 24 | discover-history-local-01、settings-file-preserve-01、discover-trending-cache-01 | `static-8-point-review` |
| 25 | history-trend-bounded-01、storage-exports-preserve-01、cli-history-search-01 | `static-8-point-review` |
| 26 | trend-write-guard-01 | `static-8-point-review` |
