# 安全巡检（2026-11-28）

## 一、本轮已修

| 问题 | 处理 | 验证 |
| --- | --- | --- |
| 默认口令 `root/123456` 无人察觉 | 启动时校验 root 密码，命中则打 WARN 日志 | 日志出现 `root still uses the seeded password (123456); change it in the console (Security)` |
| 登录无暴力破解限制 | 同一账号 5 分钟内失败 10 次后返回 `429`（code 9000），成功登录清零 | 连续 10 次错误 → 第 11 次 429；计数存 Redis `v2:loginfail:<login>` |
| 响应缺安全头 | nginx 增加 HSTS、`X-Content-Type-Options`、`X-Frame-Options`、`Referrer-Policy`、`Permissions-Policy` | `curl -I https://auth.dustlight.cn/` 五项齐全 |
| 生产曾回显验证码 | 生产实例已移除 `AUTH_DEV_EXPOSE_CODES` | `POST /v2/auth/password/forgot` 只返回 `{"sent":true}` |

## 二、仍需你决策的风险

| 风险 | 说明 | 建议 |
| --- | --- | --- |
| **root 仍是初始密码** | 启动日志已告警，但密码没改 | 登录控制台 → 安全 → 修改密码（或给我口令我改） |
| CORS 镜像任意来源 | `AllowOrigin::mirror_request()` + `allow_credentials(true)`，任意站点都能带凭据调用 API | 收敛为白名单（需要你给出控制台与各应用的 origin 列表） |
| 备份文件未加密、只在单节点 | `pg_dump` 明文落在 node-3 的 `/var/lib/auth-backups` | 加密后上传 COS/S3，或至少纳入节点备份 |
| v1 ConfigMap 明文凭据 | `auth-service-config-auth-service` 里有 SMTP 密码、COS SecretKey、腾讯云短信密钥 | 下线 v1 时删除；若继续运行，改用 Secret |
| 账号枚举 | `GET /v2/auth/available` 可判定用户名/邮箱/手机是否存在 | 已限流登录，但此接口未限流；可在网关层加频控 |
| 无 CSP | 控制台未设置 `Content-Security-Policy` | 需要先梳理内联脚本/样式，再逐步收紧 |

## 三、暴露面清单（公网可达）

| 路径 | 是否需要登录 | 说明 |
| --- | --- | --- |
| `/.well-known/openid-configuration` | 否 | 公开元数据 |
| `/jwks` | 否 | 公钥（预期公开） |
| `/v2/auth/config` | 否 | 站点名/开关 |
| `/v2/auth/captcha` | 否 | 图形验证码 |
| `/v2/auth/available` | 否 | 可用性查询（枚举风险） |
| `/v2/auth/login`、`/register`、`/password/forgot`、`/password/reset` | 否 | 已限流（登录）；注册/找回未限流 |
| `/oauth/authorize`、`/oauth/token`、`/userinfo`、`/oauth/revoke`、`/oauth/introspect` | 视端点 | 标准 OAuth 语义 |
| 其余 `/v2/**` | 是 | 需要 Bearer token |

## 四、验证

```
sweep: smoke 40 · admin_files 21 · settings 16 · password_reset 13
       oidc 36 · phone 8 · captcha 12  → 全绿
headers: HSTS / nosniff / SAMEORIGIN / Referrer-Policy / Permissions-Policy
throttle: 第 11 次错误登录 → 429 code 9000
```