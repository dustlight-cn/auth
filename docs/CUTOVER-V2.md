# v1 → v2 切换方案（auth.dustlight.cn）

## 一、切换前检查（已跑，全部通过）

| 检查项 | 结果 |
| --- | --- |
| 客户端 ID 完整性 | v1 的 109 个 `client_id` 在 v2 中 **100% 存在**（0 缺失），应用无需改配置 |
| 签名密钥 | v2 JWKS 与 v1 的公钥模数**完全一致**（同一把 RSA 密钥），v1 签发的 id_token 可用 v2 的 JWKS 验证 |
| 用户 | 55（含 bcrypt 密码哈希） |
| 组织 / 应用 | 109 组织 / 110 应用（含 console） |
| 成员关系 | 103 |
| 头像 / 应用图标 | 8 / 10 |
| 测试 | 146 项全绿（smoke 40、admin_files 21、settings 16、password_reset 13、oidc 36、phone 8、captcha 12） |
| HTTPS | `auth.dustlight.cn` 严格 TLS 200，Let's Encrypt 证书有效期至 2027-02-26 |
| 备份 | 每日 02:23 逻辑备份，已验证可生成与恢复 |

## 二、切换步骤

1. **应用侧改端点**（不需要改 client_id / secret）：
   - issuer / discovery：`https://auth.dustlight.cn`
   - authorize：`https://auth.dustlight.cn/oauth/authorize`
   - token：`https://auth.dustlight.cn/oauth/token`
   - userinfo：`https://auth.dustlight.cn/userinfo`
   - jwks：`https://auth.dustlight.cn/jwks`
2. **用户重新登录一次**：v2 使用不透明令牌（存 Redis），不接受 v1 的 JWT；因此切换瞬间所有会话需要重登。建议在低峰期执行，并提前通知。
3. **保留 v1 并行**：v1 仍在 `api.dustlight.cn` 运行，不做任何改动，作为回滚目标。
4. **观察指标**：5xx 比例、登录成功率、`/oauth/token` 延迟、审计日志中的异常登录。

## 三、回滚

应用把端点改回 v1（`https://api.dustlight.cn`）即可，v1 一直在线、数据未动；v2 中的新数据（新注册用户、新应用）如需回灌，用 `v2/migrate` 的反向脚本或人工处理。

## 四、已知差异（需要应用方知悉）

| 项目 | v1 | v2 |
| --- | --- | --- |
| `sub` | 用户名 | **用户 ID** |
| 令牌 | JWT | 不透明令牌 + refresh 轮换 |
| 权限模型 | client 自带 roles/authorities/types | 组织（Group）+ owner/member + 平台管理员 |
| realm | `/realms/{realm}/**` | 移除，一部署一 issuer |
| 授权确认 | GET/POST 返回 token 字符串 | 标准两步：GET 判断、POST `{approved}` 提交 |
| PKCE | 可选 | 公共客户端强制 S256 |
| 邮箱 / 短信 | 有 | 有（短信走腾讯云，凭据沿用 v1） |

## 五、切换后待办

1. 短信：配置 `AUTH_SMS_SECRET_ID/KEY` 并设 `AUTH_SMS_ENABLED=1`（签名"光与尘"、模板 724575 / 1097917 已内置）
2. 邮件：`AUTH_MAIL_MODE=smtp` + `AUTH_SMTP_*`（Exmail）
3. 观察一周后下线 v1，并删除 `dustlight` 里的 `auth-service-*` 工作负载
4. 把 lego 续期 CronJob 的告警接上（续期失败要能通知到人）
## 与 v1 的已知差异（有意为之）

| 项 | v1 | v2 | 说明 |
| --- | --- | --- | --- |
| access token 有效期 | 按应用配置，2–24 小时 | 15 分钟（默认） | 更短更安全；配合 refresh 轮换，客户端行为不变 |
| refresh token 有效期 | 按应用配置，1–7 天 | 30 天 | 便于长期会话；撤销仍即时生效 |
| 应用禁用状态 | `clients.status` | `apps.status` | **已按 v1 迁移**：v1 中 9 个被禁用的应用在 v2 同样为禁用 |

前两项保留 v2 的默认值（v1 的 2–24 小时访问令牌偏长）；如果确有应用依赖长令牌，可单独把该应用的 `access_token_ttl` 调大。
### v1 应用级角色标签（不迁移）

v1 的 `roles` 是**按应用（cid）绑定**的自由文本标签，例如 `default/User`（53 人）、`default/Developer`（4 人）、`813706d4fc30000/cow`（3 人），共 76 条关联、跨 55 个用户。

这些标签只在 v1 内部用于展示/管理，未进入令牌或 userinfo 声明（v1 `AuthAccessTokenConverter` 读取的是 Spring 的 `client_authorities`，与这些标签无关）。

v2 用「组织 + 组织角色（owner/member）+ 应用归属」表达权限，因此**不迁移**这些自由文本标签；`Root`/`Administrator` 两类已映射为 `platform_admins`（2 人，与 v1 一致）。