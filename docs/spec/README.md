# 形式化契约（FC-Matrix）

本目录存放各模块的形式化约束，是 Pre / Post / Invariant / State / Error 定义的唯一真实来源。

## 约定

- 每个业务模块对应一份契约文件：`docs/spec/<crate>/<module>.md`。
- 契约先行：需求变更时先更新契约，再更新测试与实现，最后做契约漂移审计。
- 每份契约必须包含 FC-Matrix 与约束到测试的追溯矩阵，模板见 `TEMPLATE.md`。
- 安全关键 / 高可靠性模块需显式记录判定依据，并升级 PBT、状态机全路径与变异测试要求。

## 变异测试

- 配置：`.cargo/mutants.toml` 仅对生产代码生成变异，排除 `src/**/tests/**` 与集成测试夹具。
- CI：`.github/workflows/mutation.yml` 自动执行。
  - Pull Request 与 `main` 分支推送：使用 `--in-diff` 只测试本次改动触及的变异，保证反馈时延。
  - 每周一 03:00 UTC 与手动触发：全量执行 clock、log、config、error 与 CLI；
    `security` 模块的独立变异基线建立后再加入全量列表，避免未收敛模块阻断全量任务。
- 本地复现：`cargo mutants --workspace --in-place --baseline skip`。

当前基线（2026-12-11）：

| 范围 | 变异体 | 被杀死 | unviable | 显式排除 | 存活 |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `clock` | 12 | 12 | 0 | 0 | 0 |
| `config` | 239 | 211 | 24 | 4 | 0 |
| `log` | 208 | 155 | 48 | 5 | 0 |
| `error` + CLI | 45 | 43 | 1 | 1 | 0 |

## 相关文档

- 面向使用者的模块 API 文档：[`docs/api/`](../api/README.md)
- `clock` API 文档：[`docs/api/rustex-core/clock.md`](../api/rustex-core/clock.md)
- `config` API 文档：[`docs/api/rustex-core/config.md`](../api/rustex-core/config.md)
- `log` API 文档：[`docs/api/rustex-core/log.md`](../api/rustex-core/log.md)
- `security` API 文档：[`docs/api/rustex-core/security.md`](../api/rustex-core/security.md)

## 当前状态

首个业务模块 `rustex-core/config`（基于 JSON Schema 的配置基础设施）已落地，
对应契约见 `docs/spec/rustex-core/config.md`。crate 级 `rustex-core::error`
模块提供统一错误码与 `ErrorCodeProvider` 基础设施，已建立独立契约
`docs/spec/rustex-core/error.md`，其错误码格式与稳定性按强制项执行。

`rustex-core::clock` 提供可注入的 Unix 毫秒时钟，契约见
`docs/spec/rustex-core/clock.md`；`rustex-core::log` 在时钟之上提供级别过滤、
文本/JSON Lines 输出与配置驱动构建，契约见 `docs/spec/rustex-core/log.md`。
日志配置 `LogConfig` 直接复用 `config` 模块的 schema、分层加载与错误码体系。

`rustex-core::security` 提供 ML-KEM（FIPS 203）、ML-DSA（FIPS 204）与
X25519 + ML-KEM-768 混合 KEM，契约见 `docs/spec/rustex-core/security.md`；
该模块按安全关键等级执行 PBT、边界值、并发与非法输入测试。

构建配置、脚手架与版本输出属于 FSVDD 1.2 节豁免范围；后续业务模块落地时
必须同步建立契约与追溯矩阵。
