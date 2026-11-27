# OpenID Connect / OAuth 2.1 支持清单

> 结论：v2 的授权服务器按 OIDC Core 与 OAuth 2.1 的行为实现，并有一套独立的
> 一致性测试（`v2/server/tests/oidc_conformance.py`，**36 项全通过**，包含用 JWKS
> 公钥验证 id_token 签名、at_hash/c_hash 校验）。v1 里"磕磕巴巴"的地方在这里逐条修正。

## 1. 端点

| 端点 | 说明 |
| --- | --- |
| `GET /.well-known/openid-configuration` | Discovery，含 issuer、各端点、response_modes、prompt_values、claims_supported、end_session_endpoint 等 |
| `GET /oauth/authorize` | 授权端点（控制台带用户令牌调用，返回是否需要同意或直接 302 带 code） |
| `POST /oauth/authorize` | 提交同意结果（JSON 返回 redirect；表单 POST 时按 response_mode 302 / form_post） |
| `POST /oauth/token` | 授权码、刷新令牌、客户端凭据 |
| `POST /oauth/revoke` | RFC 7009 撤销 |
| `POST /oauth/introspect` | RFC 7662 自省 |
| `GET /userinfo` / `POST /userinfo` | OIDC UserInfo（两种方法都支持） |
| `GET /jwks` | RS256 公钥集，带 `kid` / `alg` / `use` |
| `GET /oauth/logout` | RP-initiated logout：`id_token_hint` + `post_logout_redirect_uri` + `state` |

## 2. 授权请求参数

| 参数 | 行为 |
| --- | --- |
| `client_id` / `redirect_uri` | 必须精确匹配注册值；**未验证通过前绝不重定向** |
| `response_type` | 只支持 `code`，其它值回 `unsupported_response_type` |
| `scope` | 未指定时用应用全部 scope；未知 scope 回 `invalid_scope` |
| `state` | 成功与错误响应都会原样回传 |
| `nonce` | 写入 id_token |
| `code_challenge` / `code_challenge_method` | **公共客户端强制 PKCE**；只接受 `S256`，`plain` 被拒 |
| `prompt` | `none`（无同意时回 `consent_required`）、`consent`（强制同意页）、`login`（回 `login_required`）、`select_account`（接受，等价默认） |
| `max_age` | 早于该秒数的会话回 `login_required` |
| `response_mode` | `query`（默认）与 `form_post`（自动提交的 HTML 表单） |
| `login_hint` | 接受（当前不改变行为） |

## 3. 错误语义

- 客户端与 `redirect_uri` 校验失败 → **400 JSON**（不能重定向到未验证的地址）；
- 其余错误 → **302 到 redirect_uri**，参数为 `error` / `error_description` / `state`；
- 错误值均为 OIDC 标准值：`invalid_request`、`invalid_scope`、`unsupported_response_type`、
  `login_required`、`consent_required`、`access_denied`。

## 4. id_token 声明

`iss`（与 discovery 一致）、`sub`（**用户 ID，不是用户名**）、`aud`、`azp`、`iat`、`exp`、
`auth_time`、`nonce`（回传）、`at_hash`（S256 左半）、`c_hash`（S256 左半，授权码换取的令牌才有）、
`sid`（会话 id，用于登出）、`gid`（应用所属组织，非标准扩展）、
以及按 scope 返回的 `name` / `preferred_username` / `picture` / `email` / `email_verified` /
`phone_number` / `phone_number_verified` / `updated_at`。

签名：**RS256**，头里带 `kid`，可用 `/jwks` 验证（测试里真的用公钥验证了签名）。

## 5. PKCE 规则（OAuth 2.1）

| 客户端类型 | 授权时 | 换令牌时 |
| --- | --- | --- |
| 公共（`is_public=true`） | **必须** `code_challenge` + `S256` | **必须** `code_verifier`（43–128 字符） |
| 机密（有 secret） | 可选 | 带 challenge 时同样校验 |

`code_challenge_method=plain` 一律拒绝；授权码单次使用（GETDEL）。

## 6. 客户端认证

`client_secret_basic`、`client_secret_post`、以及公共客户端的 `none`（仅 `client_id`）。
Discovery 里的 `token_endpoint_auth_methods_supported` 与实现一致。

## 7. 与 v1 的差异（有意）

- 删除 `implicit` 与 `password` 模式（OAuth 2.1）；
- 删除 `/realms/{realm}/**`（v1 的假多租户），改为一部署一 issuer；
- `sub` 从 username 改为用户 ID；
- 授权确认从"POST 一个 JSON 返回 token 字符串"改为标准的两步：
  `GET` 判断是否需要同意 → `POST {approved}` 提交；
- 只支持 `S256`（v1 允许 plain）。

## 8. 验证

```
python3 v2/server/tests/oidc_conformance.py http://<host>:30703
  → 36/36 通过（discovery、PKCE、id_token 声明与签名、at_hash/c_hash、
     prompt/max_age 错误重定向、form_post、userinfo GET/POST、RP 登出）
```

## 9. 明确未实现（不是"没支持好"，是不在范围内）

- 混合流（`response_type=code id_token`）、`request` / `request_uri` 参数（discovery 中声明为 false）；
- 前端/后端通道登出（frontchannel/backchannel logout，discovery 中声明为 false）；
- 动态客户端注册（RFC 7591）、PAR（RFC 9126）、设备流（RFC 8628）；
- `offline_access` 的"仅在被请求时发 refresh token"语义：当前只要应用允许 `refresh_token` 就发；
- 多语言 `ui_locales`、`claims` 参数。