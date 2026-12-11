# 形式化契约（FC-Matrix）

本目录存放各模块的形式化约束，是 Pre / Post / Invariant / State / Error 定义的唯一真实来源。

## 约定

- 每个业务模块对应一份契约文件：`docs/spec/<crate>/<module>.md`。
- 契约先行：需求变更时先更新契约，再更新测试与实现，最后做契约漂移审计。
- 每份契约必须包含 FC-Matrix 与约束到测试的追溯矩阵，模板见 `TEMPLATE.md`。
- 安全关键 / 高可靠性模块需显式记录判定依据，并升级 PBT、状态机全路径与变异测试要求。

## 相关文档

- 面向使用者的模块 API 文档：[`docs/api/`](../api/README.md)
- `config` API 文档：[`docs/api/rustex-core/config.md`](../api/rustex-core/config.md)

## 当前状态

首个业务模块 `rustex-core/config`（基于 JSON Schema 的配置基础设施）已落地，
对应契约见 `docs/spec/rustex-core/config.md`。crate 级 `rustex-core::error`
模块提供统一错误码与 `ErrorCodeProvider` 基础设施，已建立独立契约
`docs/spec/rustex-core/error.md`，其错误码格式与稳定性按强制项执行。

构建配置、脚手架与版本输出属于 FSVDD 1.2 节豁免范围；后续业务模块落地时
必须同步建立契约与追溯矩阵。
