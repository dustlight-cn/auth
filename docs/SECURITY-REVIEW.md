# 安全巡检（2026-11-29 更新）

> 上一版是 11-28，当时列的多数问题已经处理，这里同步现状。

## 一、已处理

| 问题 | 处理 | 验证方式 |
| --- | --- | --- |
| root 使用初始口令 | 迁移时已改为 v1 原密码（bcrypt `$2a$10$HCk…`），启动日志不再出现种子密码告警 | 日志无 `seeded password`；`123456` 登录返回 401 |
| 登录无暴力破解限制 | 同账号 5 分钟内失败 10 次返回 429，并带 `Retry-After: 60` | 连续 10 次 401 → 第 11 次 429 + `Retry-After: 60` |
| HTTP 明文可访问 | Traefik 中间件强制 301 跳 HTTPS；ACME 路径单独保留明文 | `http://…/login` → 301；`http://…/.well-known/acme-challenge/x` → 不跳转 |
| 缺安全响应头 | nginx 设置 HSTS、CSP、`X-Content-Type-Options`、`X-Frame-Options`、`Referrer-Policy` | `curl -I https://auth.dustlight.cn/login` 五项齐全 |
| 缺 CSP | 已配置 `default-src 'self'`，仅放行 reCAPTCHA 所需的 Google 域名 | 控制台 0 条 CSP 违规（浏览器日志实测） |
| CORS 无收敛手段 | 新增 `AUTH_CORS_ORIGINS` 白名单；未配置时保持原有镜像行为 | 测试实例设白名单：允许的 Origin 回显，其他无 ACAO |
| 备份明文落单节点 | `pg_dump` → AES-256-GCM 加密 → 上传 COS，本地保留 7 份 | 备份任务上传 80972 字节；恢复演练还原 55/110/109 |
| 生产曾回显验证码 | 生产实例无 `AUTH_DEV_EXPOSE_CODES` | 找回密码只返回 `{"sent":true}` |
| 头像/图标丢失无人发现 | 每日 `auth-media-check`：逐个 HEAD 数据库引用的对象 | 实测 19 个对象 0 缺失 |

## 二、仍需你决策

| 风险 | 现状 | 建议 |
| --- | --- | --- |
| CORS 仍镜像任意来源 | 未配置 `AUTH_CORS_ORIGINS`；无 `allow_credentials`，攻击站点拿不到 Bearer token | 给出真实应用域名后即可开启白名单 |
| `/v2/auth/available` 可枚举账号 | 未限流（`login` 已限流） | 需要的话可加"按账号+IP 的宽松限流"，或在网关层做频控 |
| 注册 / 找回密码未限流 | 每次都要验证码；`forgot` 返回恒定文案 | 如需防止批量注册，可加同 IP 上限 |
| v1 ConfigMap 明文凭据 | `auth-service-config-auth-service` 含 SMTP / COS / 腾讯云密钥 | v1 下线时删除；若继续运行，应改为 Secret |
| 单节点依赖 | PostgreSQL/Redis 与业务都在 node-3 | 见 `RUNBOOK.md` 6.5 节的风险与恢复顺序 |
| 备份密钥与备份同集群 | `auth-backup-key` 在 dustlight 命名空间 | 建议把密钥另存一份到集群外 |

## 三、暴露面（公网可达）

| 路径 | 登录 | 说明 |
| --- | --- | --- |
| `/.well-known/openid-configuration`、`/jwks` | 否 | 公开元数据 |
| `/v2/auth/config`、`/v2/auth/captcha` | 否 | 前端开关与图形码 |
| `/v2/auth/available` | 否 | 可用性查询（枚举风险见上） |
| `/v2/auth/login`、`/register`、`/password/forgot`、`/password/reset` | 否 | 登录已限流 |
| `/oauth/authorize`、`/oauth/token`、`/userinfo`、`/oauth/revoke`、`/oauth/introspect` | 视端点 | introspect 需要客户端认证 |
| 其余 `/v2/**` | 是 | 需要 Bearer token；管理端点另需平台管理员 |

## 四、验证

```
单测：13 项
集成：smoke 42 · admin_files 28 · settings 16 · password_reset 14 · oidc 37
      phone 8 · security 6 · authorization 21 · sessions 18 · tokens 9
      errors 7 · captcha 12  → 218 项全绿
其它：严格 TLS 200、HTTP→HTTPS 301、429 带 Retry-After、备份/恢复演练通过
```