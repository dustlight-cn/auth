# 产品设计与优化建议（独立于第一版重构）

> 本文只讨论**产品层面**的改进，不进入第一版「Rust + PostgreSQL 重构」的实现范围。
> 第一版的目标是**行为等价**（见 `docs/rust-rewrite/README.md` 的兼容性清单）。
> 结论均标注了证据（端点 / 字段 / Java 类），标注「(推断)」的条目建议联调时复核。

## 0. 一句话结论

现状是「OAuth2 授权中心 + 用户中心打包成的一套多应用 SSO 基座」：功能面完整，但**安全底座（密钥、会话、审计）薄弱**，缺少从「能发令牌」到「能运营」的能力。建议按 **账号安全 → 协议标准化 → 密钥/应用生命周期 → 多租户与组织 → 后台与开发者体验 → 审计与可观测性** 六条主线分三批推进。

## 1. 现状盘点

### 1.1 功能地图

| 模块 | 主要端点 | 备注 |
| --- | --- | --- |
| 注册 / 登录 | `POST /v1/user`、`POST /v1/token`、`POST /v1/code/registration/{email,phone}` | 登录支持 username/email/phone，强制 reCAPTCHA |
| 个人中心 | `GET /v1/user`、`PUT /v1/user/{password,email,phone}`、`PUT /v1/password` | `GET /v1/user` 需 `read:user` scope |
| 用户管理 | `GET|POST /v1/users`、`PUT /v1/users/{uid}/{ban,password,email,phone,gender,nickname,avatar,unlock-at,expired-at}` | 封禁时删除该用户全部令牌 |
| 应用管理 | `/v1/clients/**` 与 `/v1/users/{uid}/clients/**` 两套镜像端点 | 配置靠 8 个单字段 PUT 修改 |
| 角色 / 权限 | `/v1/roles`、`/v1/authorities`、`/v1/roles/{rid}/authorities`、`/v1/users/{uid}/roles` | 应用内 RBAC |
| 作用域 / 授权模式 | `/v1/scopes`、`/v1/types` + 应用绑定子路径 | 全局字典 |
| 授权 | `GET|POST /v1/oauth/authorization` | 请求存 `HttpSession` |
| 令牌 | `POST /v1/oauth/token`、`POST /v1/token`、`DELETE /v1/token`、`/v1/token/validity`、`/v1/jws`、`/v1/jwk` | 访问令牌是 36 位 UUID；JWT 需显式换 |
| OIDC | `/.well-known/openid-configuration`、`/realms/{realm}/...`、`/v1/userinfo` | discovery 与实现有偏差 |

### 1.2 数据模型（`scheme.sql`）的关键缺口

- `users`：无 `mfa_*`、无 `last_login_at`、无 `password_updated_at`、无 `failed_login_count/locked_until`
- `clients`：`redirectUri` 是逗号分隔长文本；无 `secret_updated_at`、无 `deleted_at`、无配额
- `client_scope.autoApprove`：**没有任何写接口**（`addScopes` 固定传 `false`），只有 `data.sql` 给 `default` 写了 1
- `resources` / `client_resource`：**死模型**，无任何 CRUD 端点
- 无审计表、无会话表、无授权（grant）表、无多密钥表
- 内置权限 19 项、内置角色 4 个（`User/Developer/Administrator/Root`）、内置 scope 只有 `read:user`、`read:client`

## 2. 问题清单（安全 > 可用性 > 开发者体验 > 运营）

### 2.1 安全

| ID | 问题 | 证据 | 影响 |
| --- | --- | --- | --- |
| S1 | 签名私钥与 reCAPTCHA 密钥硬编码在仓库 | `application.yaml`、`docs/ServiceConfig.md`；`GET /v1/jwk` 由同一私钥导出 | 用默认配置的部署可被任意伪造 JWT；密钥无法轮换（JWT header 无 `kid`） |
| S2 | PKCE 可选、`plain` 仍被接受 | `PkceAuthorizationCodeTokenGranter` 仅在带 `code_challenge` 时校验；discovery 宣告 `["S256","plain"]` | 不满足 OAuth 2.1；公共客户端授权码可重放 |
| S3 | 撤销/自省语义不标准 | `DELETE /v1/token` 只删当前 Bearer 的那一个；discovery 却把它当 `revocation_endpoint`，把 `/v1/token/validity` 当 `introspection_endpoint`（无效令牌抛错误而非 `{"active":false}`） | 标准 OAuth 客户端库无法对接 |
| S4 | 改密/重置密码后旧令牌仍有效 | 三个改密入口都只 `updatePassword`，只有 `ban`/`DELETE` 才 `deleteUserToken` | 账号被盗后改密无法踢掉攻击者 |
| S5 | 无 MFA / Passkey | `users` 无因子字段 | 无法服务有安全要求的客户 |
| S6 | 无防爆破；存在匿名枚举 | `POST /v1/token`、`/v1/user` 无失败计数；`GET /v1/username|email|phone/{x}` 不在资源服务器匹配列表内 (推断) | 可无限撞库、可批量探测账号 |
| S7 | 逐 scope 授权语义不完整 | `POST /v1/oauth/authorization` 把 scope 转成 `scope.<name>=true`，但处理器只看 `user_oauth_approval`；审批写入内存 store，读取却走 Redis `TokenApprovalStore` | 授权页「已授权」恒为 false；重启/多副本丢失；只传 `approved=true` 不传 `scope` 时记 DENIED |
| S8 | 应用密钥「只见重置、不见创建」 | `DefaultClient.getClientSecret()` 是 `@JsonIgnore`；唯一明文出口是 `PUT /v1/clients/{cid}/secret` | 新建应用拿不到密钥，必须先作废旧密钥 |
| S9 | 跨租户角色重挂 | `PUT /v1/roles?clientId=X` 只校验 `#clientId` 归属，body 的 `rid` 任意；`ON DUPLICATE KEY UPDATE ... cid=#{cid}` 会重挂他方角色 | 可直接提权 |
| S10 | 内置权限/角色可删除 | `DELETE /v1/authorities` 可删 `AUTHORIZE` 等；无 `builtin` 标记 | 一次误操作可让全站授权失效 |
| S11 | CORS 通配 + 凭据、审批无 Origin/CSRF 校验 | `Constants.CrossOrigin.origin = "*"` + `allowCredentials=true`；`csrf().disable()` | 跨域部署失败；审批请求可被跨站触发 |
| S12 | 应用「禁用」不生效；删除即物理删除 | 令牌端点不检查 `clients.status`；`DELETE` 级联删除角色/成员/权限 | 下架应用仍能换令牌；误删不可恢复 |

### 2.2 可用性

| ID | 问题 | 证据 |
| --- | --- | --- |
| U1 | 登录态只有 access token、无 refresh、存 localStorage | `auth-ui/src/boot/auth-client-axios.ts`；`default` 应用无 `client_type` 行 → `isSupportRefreshToken()` 为 false，2 小时后强制重登 |
| U2 | 用户看不到/撤销不了「我授权了哪些应用」 | 无 grants 查询/撤销端点；`GET /v1/oauth/authorization` 的 `count` 只是该应用的在线令牌数 |
| U3 | 新建应用后拿不到密钥 | 同 S8 |
| U4 | 无批量操作、无排序 UI | `clients.vue`/`Users.vue` 仅 10 条/页 + 搜索 |
| U5 | 分页不稳定、`limit` 无上限 | `limit` 无校验；缺省无 `ORDER BY` → offset 翻页会漏/重 |
| U6 | 授权页信息与错误呈现不足 | 仅展示 name/description/scope/owner；`response_type` 只接受 `code`/`token`，而 discovery 宣告了 `id_token`/`form_post` |

### 2.3 开发者体验

| ID | 问题 | 证据 |
| --- | --- | --- |
| D1 | 文档与实现不一致 | 文档写 `sub=uid`、`authorize_endpoint=/v1/oauth/authorize`；实现是 `sub=username`、`{base}/authorize`；`email_verified` 恒为 true |
| D2 | 错误模型不符合 RFC 6749 | `OAuth2Exception` 返回 `{code,message,details}` 400；登录失败映射 403；`userinfo` 无 scope 校验 |
| D3 | 无沙箱/用量/Webhook | 无事件订阅、无测试令牌 |
| D4 | 配置项割裂 | 8 个单字段 PUT；`additionalInformation` 有 service 方法但无 controller |
| D5 | 搜索依赖 MySQL ngram 全文索引 | `MATCH ... AGAINST`，迁 PG 后语义必变 |
| D6 | SDK 只有前端 axios | 无 Java/Go/Python/Rust SDK |

### 2.4 运营

| ID | 问题 | 证据 |
| --- | --- | --- |
| O1 | 无审计日志 | 只有 `logger.debug`，生产默认不可查 |
| O2 | 无指标/告警；有阻塞型 Redis 扫描 | `EnhancedRedisTokenStore.deleteUserToken` 用 `SCAN COUNT Long.MAX_VALUE` |
| O3 | `realm` 只是 URL 装饰 | 仅影响 `iss` 与 token 路径，数据层无 `realm` 列 |
| O4 | 无组织/团队模型 | `client_members(cid,uid)` 无角色、无邀请 |
| O5 | 用户列表字段裁剪靠序列化注解 | 公开分支 `SELECT *` + `PublicUser` 上的 `@JsonIgnore`，无 DTO 投影 |

## 3. 改进方案

> 原则：**老端点不改形状，新能力一律新增端点**；所有写操作产生审计事件；所有新表带 `realm`（第一版留空）。

### 3.1 账号安全

- `POST /v1/user/mfa/totp/{enroll,verify}`、`GET/DELETE /v1/user/mfa[/{fid}]`、`POST /v1/user/webauthn/...`
- `GET /v1/user/sessions`、`DELETE /v1/user/sessions/{sid}`、`DELETE /v1/user/sessions?except=current`
- `POST /v1/oauth/token` 增 `mfa_code`，接受 `acr_values`；令牌与 id_token 带 `amr/acr`
- 新表：`user_mfa(fid,uid,type,secret_enc,public_key,sign_count,...)`、`sessions(sid,uid,client_id,amr,ip,ua,revoked_at)`、`login_events(...)`；`users` 增 `mfa_required/password_updated_at/last_login_at/failed_login_count/locked_until`
- **改密/重置/解绑 MFA/封禁统一调用 `revokeAllSessions`**（修 S4）

### 3.2 协议与令牌治理

- 标准端点：`POST /v1/oauth/introspect`（RFC 7662，无效返回 `{"active":false}` 200）、`POST /v1/oauth/revoke`（RFC 7009）、`POST /v1/oauth/par`（RFC 9126）、设备码流程、DPoP
- 授权端点补齐 `response_mode=form_post`、`prompt`、`max_age`、`login_hint`、`id_token_hint`；**或**从 discovery 移除未实现项（修 U6/D1）
- 默认策略：公共客户端强制 PKCE、移除 `plain`；access token ≤ 15 分钟；refresh token 单次使用 + 重放检测（整族撤销）
- 新表：`refresh_token_family`、`par_requests`、`device_codes`、`jwks_keys`（支持双 `kid` 轮换）

### 3.3 应用与密钥生命周期

- `POST /v1/clients` 响应**新增** `secret`（仅一次）+ `secret_prefix`；`GET/POST/DELETE /v1/clients/{cid}/secrets[/{sid}]` 支持多密钥与宽限期吊销
- `PATCH /v1/clients/{cid}` 整体更新；`client_redirect_uris(cid,uri)` 子表替代逗号分隔字段
- `clients` 增 `secret_updated_at`、`deleted_at`；**令牌端点检查 `status`**（修 S12）
- 交互：创建后弹「仅显示一次」密钥卡片；轮换向导三步（生成 → 观察期 → 吊销）

### 3.4 多租户与组织

- `GET|POST /v1/realms`、`/v1/realms/{realm}/users|clients|...`；`users/clients/roles/authorities` 加 `realm` 列
- `POST /v1/orgs`、`/v1/orgs/{oid}/members`、`/v1/orgs/{oid}/invitations`（owner/admin/member）
- `GET /v1/users/{uid}/grants`、`DELETE /v1/users/{uid}/grants/{cid}`（用户侧「我的授权」）
- 新表：`realms`、`organizations`、`org_members`、`invitations`、`oauth_grants`（同时解决 S7/U2）

### 3.5 后台与开发者体验

1. 游标分页 `?cursor=&limit=`（`limit ≤ 100`，稳定排序），保留 offset/limit 到 v2
2. 批量操作 `PATCH /v1/users`、`POST /v1/users/bulk-actions` + `GET /v1/tasks/{id}`
3. 审计查询 `GET /v1/audit-logs?actor_type=&action=&from=&to=&cursor=`
4. 错误模型 v2：`Accept: application/vnd.dustlight.v2+json` 时返回 `{"error","error_description"}` 并统一 401/403
5. OpenAPI 补 `x-required-permission`、错误码枚举、示例；生成 Java/Go/Rust SDK；增加 sandbox realm
6. Webhook：`POST /v1/webhooks`，事件 `user.created`、`client.secret_rotated`、`grant.revoked`；签名头 + 重试 + 死信

### 3.6 审计与可观测性

- `audit_logs(id,at,realm,actor_type,actor_id,action,target_type,target_id,before_json,after_json,ip,ua,request_id,result)`
- 指标：`auth_token_issued_total{grant_type}`、`auth_login_total{result}`、`auth_authorize_approved_total`、`auth_introspect_total{active}`、`auth_redis_scan_duration_seconds`
- 告警：登录失败率 > 20%（5 分钟）、refresh 重放、JWKS 轮换失败、token 端点 P99 > 500ms

## 4. 优先级与路线图

| 批次 | 内容 | 人日 |
| --- | --- | --- |
| **P0 安全必做** | 密钥出仓库 + `kid` 轮换；改密吊销会话；限速与失败计数；收敛账号枚举；密钥创建可见一次 + 多密钥轮换；标准 revoke/introspect；审批落库；修跨租户重挂；内置项保护；CORS 白名单；内置 OIDC scope；`status` 生效 + 软删除 | 45 |
| **P1 体验与治理** | MFA(TOTP)；会话/设备管理；我的授权；游标分页；应用整体 PATCH；后台表格化 + 批量；审计日志；强制 PKCE；refresh 轮换；错误模型 v2 + SDK | 85 |
| **P2 生态与商业化** | realm 真隔离；组织/团队；Passkey；DPoP/PAR/设备码；Webhook；沙箱；指标/配额/计费；ReBAC 查询 | 138 |

建议排期按 **×1.4** 计（含测试联调）：P0 可与重构并行，P1 与重构的令牌/授权模块同批联调，P2 在发布后 1-2 个季度。

## 5. 第一版重构的边界（不可变清单）

- 端点集合与路径（含 `/v1/users/{uid}/clients/**` 镜像端点、已 `@Deprecated` 的 `POST /v1/code/registration`）
- 令牌响应体：`access_token`、`token_type`、`refresh_token`、`expires_in`（剩余秒）、`scope`（空格分隔）、额外字段平铺（如 `id_token`）
- `uid` 为 JSON **字符串**；分页体 `{"count","data"}`；错误体 `{"code","message","details"}` 与状态码映射
- `sub=username`、`iss/aud`、`/v1/userinfo` 不校验 scope、PKCE 可选、授权码 15 分钟
- 密码/用户名正则、`limit` 默认 10、搜索子串语义、`/v1/api-doc` 系列端点

**延后到后续版本**：3.x 的全部新端点与新表、`sub` 语义调整、`limit` 上限、移除 `implicit`、错误体变更、`realm` 真隔离。

## 6. 迁移与验证建议

1. **先建行为契约测试集**：对 30+ 关键端点（含错误分支）录制当前响应，Rust 版逐条比对，作为第一版唯一验收标准。
2. **Redis 不追平 JDK 序列化**：升级时让旧令牌/授权码全部失效（换 key 前缀），release note 明示「需重新登录」。
3. **搜索回归**：PG 侧用 `pg_trgm`/`ILIKE` 复刻，用真实数据做「同 query 结果集对比」，第一版先做到「超集」而非「完全一致」。
4. **时间字段**：以基线录制为准（当前实现输出 RFC3339，接受 epoch 毫秒输入）。
5. **灰度按 `client_id` 切流**：新旧实例并行，令牌存储共享或双写。