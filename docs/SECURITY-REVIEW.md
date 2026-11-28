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
## 五、追加加固（同日第二轮）

| 项目 | 内容 | 验证 |
| --- | --- | --- |
| CSP | 控制台增加 `Content-Security-Policy`（`default-src 'self'`、`script-src 'self'`、`style-src 'self' 'unsafe-inline'`、`img-src 'self' data: https:`、`frame-ancestors 'self'`） | headless 浏览器打开登录页：字体/样式正常、控制台 0 条 CSP 违规 |
| 安全回归用例 | 新增 `tests/security.py`：暴力破解限流（401 → 429）、五个安全响应头 | `security: pass=8 fail=0`（https）；测试实例上 3 项 |
| 巡检接入 | `sweep.sh` 加入 security，集群内 CronJob 同步更新镜像 | 8 个套件全绿：40+21+16+13+36+8+3+12 = **149 项**（https 上 154） |

CSP 上线后控制台实测：登录页两个输入框、按钮、Google Sans 字体均正常，`/` 未登录时正确跳转 `/login`，无 CSP 违规。
## 六、第三轮：关闭旁路 + 限流落地方式

| 项目 | 处理 | 验证 |
| --- | --- | --- |
| **关闭 NodePort 30704** | 控制台只保留 ingress 入口（`web.service.type=ClusterIP`） | `http://192.168.199.97:30704` 已不通；`https://auth.dustlight.cn` 200 |
| 注册 / 找回 / 可用性 / 验证码接口限流 | 新增 `throttle` 模块，按客户端地址计数（30 次/10 分钟、120 次/分钟、300 次/分钟） | 见下：默认不生效，需显式开启 |
| 登录暴力破解 | 保持按**账号**限流（10 次/5 分钟），不依赖 IP | 生产实测：10×401 → 429 |
| 真实客户端 IP | k3s traefik 目前把上游代理地址写进 `x-forwarded-for`（观测到 `10.42.2.x`，即集群内地址），首段不是真实用户 IP | 因此 IP 限流默认关闭，避免"一个桶限所有人"的误伤 |

**要启用按 IP 限流**，需要先把真实 IP 透传进来，二选一：

1. 在 traefik 上配置 `forwardedHeaders.trustedIPs` 信任入口 nginx，并通过 `--entrypoints.web.forwardedHeaders.insecure=false` 等参数让其解析真实 IP；
2. 或在入口 nginx 上直接做限流（`limit_req_zone`），集群内部只保留按账号限流。

配置好真实 IP 后，给服务加环境变量 `AUTH_TRUSTED_PROXY=1` 即可启用按 IP 的限流（代码已就绪）。

实测：
```
注册接口（内部直连，未知来源）→ 不限流，避免误伤
登录（按账号）→ 第 11 次 429
sweep → 8 个套件全绿（149 项）
```
## 七、第四轮：密码强度与 CORS

| 项目 | 处理 | 验证 |
| --- | --- | --- |
| 弱口令 | 注册/改密新增强度校验：少于 8 位、命中常见口令表（30+ 条）、包含用户名、字符种类少于 3 | `password` → 400「too common」；`aaaaaaaa` → 400「too simple」；`pokemon123`（用户名 pokemon）→ 400「must not contain the username」；强密码可注册 |
| CORS 凭据 | 去掉 `Access-Control-Allow-Credentials`：API 认证只用 Bearer token，不需要跨域带 cookie | 预检响应头仍在，但不再返回 Allow-Credentials |
| 测试适配 | 套件里的口令从 `Passw0rd!` 换成 `Tq7#vLm2pR`（旧口令本就在常见表里） | sweep 全绿 |

巡检结果（集群内）：

```
smoke 40 · admin_files 21 · settings 16 · password_reset 13
oidc 36 · phone 8 · security 6 · captcha 12  = 152 项
```
## 十四、外部可达面复核（第十一轮）

逐个探测公网入口，确认都落到正确处理器、没有被 SPA 兜底：

| 路径 | 结果 | 类型 |
| --- | --- | --- |
| `/v2/me`（无 token） | 401 | JSON |
| `/v2/auth/config` | 200 | JSON |
| `/v2/openapi.json` | 200 | JSON |
| `/jwks` | 200 | JSON |
| `/.well-known/openid-configuration` | 200 | JSON |
| `/healthz` | 200 | 空体 |
| `/readyz` | 200 | `{"status":"ready"}` |
| `/v2/definitely-not-a-route` | 404 | JSON |
| `/oauth/token`（无客户端认证） | 401 | JSON |
| `/v2/auth/logout`（POST，无 token） | 401 | JSON |
| `/`、`/security`、`/organizations/2001/apps`、`/admin/users`、`/docs`、`/login` | 200 | SPA（`id="app"`） |
| `/v2/site/icon` | 200 | image/png |
| `/assets/index-*.js` | 200 | application/javascript |

结论：API 路径全部返回 JSON（不会误落 SPA），前端深链接刷新正常，静态资源与图标正常。