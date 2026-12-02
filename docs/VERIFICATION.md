# V2 验证记录（2026-12-02）

> 这份文档只记录"怎么验的、结果是什么"，方便交接时复核；状态汇总见 `STATUS.md`。

## 一、自动化测试

| 套件 | 项数 | 结果 |
| --- | --- | --- |
| smoke | 42 | 全绿 |
| admin_files | 28 | 全绿 |
| settings | 37 | 全绿 |
| password_reset | 14 | 全绿 |
| app_transfer | 12 | 全绿 |
| mcp | 23 | 全绿 |
| oidc_conformance | 37 | 全绿 |
| phone | 8 | 全绿 |
| security | 6 | 全绿 |
| authorization | 21 | 全绿 |
| sessions | 18 | 全绿 |
| tokens | 9 | 全绿 |
| errors | 7 | 全绿 |
| captcha | 12 | 全绿 |
| **合计** | **274** | **全绿** |

另有 Rust 单元测试 13 项，`cargo clippy` 零告警。

运行方式（集群内）：

```bash
kubectl -n agent exec deploy/devbox -- bash /workspace/auth/v2/server/tests/sweep.sh
```

测试打的是独立实例 `auth-v2-test`（库 `auth_test`），不会污染生产数据。

## 二、生产端到端旅程

### 公开客户端（PKCE）

注册 → 登录 → 建组织 → 建应用 → 授权确认 → 换令牌 → `/userinfo` → 撤销授权 → 令牌失效。

```
JOURNEY: pass=14 fail=0
```

### 机密客户端

建机密客户端 → `client_credentials` → 授权码 + Basic 认证 → 刷新轮换 → 旧 refresh 被拒 → 登出 → 会话失效。

```
CONFIDENTIAL JOURNEY: pass=11 fail=0
```

## 三、界面

| 检查 | 结果 |
| --- | --- |
| 12 个页面渲染 | 标题正确、0 控制台异常、0 失败请求 |
| 响应式（9 页 × 1440 / 390 / 320） | 27 组 0 横向溢出、0 JS 异常 |
| 样式门禁 | 0 处内联 `style=` |
| i18n | 353 个键，中英各一份，无缺失/重复 |
| 无障碍 | 密码输入有 `<label for>`，图标按钮有 `aria-label` |

## 四、运维链路

| 链路 | 做法 | 结果 |
| --- | --- | --- |
| 备份 | 手动触发 `auth-backup` | 加密上传 80972 字节 |
| 恢复 | 手动触发 `auth-restore-drill` | 还原 55 用户 / 110 应用 / 109 组织 |
| 证书 | 严格 TLS + 检查/续期任务 | CN 正确、89 天后到期、续期幂等 |
| 媒体完整性 | 手动触发 `auth-media-check` | 19 个对象 0 缺失 |
| 回归 | 每日 `auth-sweep` | 251 项全绿 |

## 五、安全

| 项 | 结果 |
| --- | --- |
| HTTP → HTTPS | 301，ACME 路径不跳转 |
| 安全响应头 | HSTS / CSP / nosniff / XFO / Referrer-Policy 齐全 |
| 登录限流 | 10 次失败后 429，带 `Retry-After: 60` |
| 管理接口无 token | 401 |
| introspection 无客户端认证 | 401 |
| CORS | 支持 `AUTH_CORS_ORIGINS` 白名单（生产暂未启用） |

## 六、数据迁移核对

| 项 | v1 | v2 |
| --- | --- | --- |
| 用户 | 55 | 55（含 root 的密码与头像） |
| 管理员 | 2 | 2 |
| 组织 | 109 | 109 |
| 应用 | 110 | 110（其中 9 个按 v1 置为禁用） |
| 头像 | 8 | 8（逐个 200） |
| 应用图标 | 10 | 10（逐个 200） |
| 成员关系 | v1 有效 53 → 43 | 152（含 owner 自动成员） |

已知差异（有意保留）：access token 15 分钟、refresh 30 天；v1 的应用级角色标签不迁移。

## 七、如何复跑

```bash
# 全量回归（集群内）
kubectl -n agent exec deploy/devbox -- bash /workspace/auth/v2/server/tests/sweep.sh

# 单个套件
kubectl -n agent exec deploy/devbox -- python3 /workspace/auth/v2/server/tests/smoke.py \
  http://auth-v2-test.dustlight.svc.cluster.local:8080

# 备份 / 恢复 / 证书 / 媒体巡检
kubectl -n dustlight create job --from=cronjob/auth-backup backup-now
kubectl -n dustlight create job --from=cronjob/auth-restore-drill drill-now
kubectl -n dustlight create job --from=cronjob/auth-cert-check cert-now
kubectl -n dustlight create job --from=cronjob/auth-media-check media-now
```