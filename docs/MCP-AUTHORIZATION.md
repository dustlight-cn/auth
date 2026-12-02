# MCP 授权（OAuth 2.1）

本服务可以给 [Model Context Protocol](https://modelcontextprotocol.io) 的客户端/服务端当授权服务器。
MCP 授权规范要求的几项都在这里实现了，不需要额外网关。

## 支持的规范

| 规范 | 实现 |
| --- | --- |
| OAuth 2.1 授权码 + PKCE（S256 强制） | ✅ public client 必须带 `code_challenge` |
| RFC 8414 授权服务器元数据 | ✅ `/.well-known/oauth-authorization-server`（与 OIDC discovery 相同内容） |
| RFC 7591 动态客户端注册 | ✅ `POST /oauth/register`（public / confidential 都支持） |
| RFC 8707 Resource Indicators | ✅ 授权与令牌请求都接受 `resource`，令牌 audience 绑定到该资源 |
| RFC 9207 `iss` 响应参数 | ✅ 授权成功/失败响应都带 `iss`，discovery 里声明支持 |
| RFC 7662 Token Introspection | ✅ 返回 `aud` / `resource`（需要客户端认证，见下） |
| JWT 访问令牌 | ✅ DCR 注册的客户端默认签发 RS256 JWT（`/jwks` 可验签） |
| refresh token 轮换 | ✅ 30 天，带并发重放宽限 |

## 客户端流程

```bash
# 1. 发现
curl https://auth.example.com/.well-known/oauth-authorization-server

# 2. 动态注册（MCP 客户端通常自动做）
curl -X POST https://auth.example.com/oauth/register \
  -H 'Content-Type: application/json' \
  -d '{
    "client_name": "My MCP client",
    "redirect_uris": ["http://localhost:33418/callback"],
    "token_endpoint_auth_method": "none",
    "scope": "openid profile email",
    "software_id": "my-mcp-client"
  }'
# -> 201 {"client_id":"...","client_id_issued_at":...,"token_endpoint_auth_method":"none",...}

# 3. 授权（PKCE + resource）
https://auth.example.com/oauth/authorize?
  client_id=...&redirect_uri=http://localhost:33418/callback&response_type=code&
  scope=openid%20profile%20email&state=...&
  resource=https://mcp.example.com/mcp&
  code_challenge=...&code_challenge_method=S256

# 4. 换令牌
curl -X POST https://auth.example.com/oauth/token \
  -d grant_type=authorization_code -d code=... \
  -d redirect_uri=http://localhost:33418/callback \
  -d client_id=... -d code_verifier=... \
  -d resource=https://mcp.example.com/mcp
```

访问令牌是 JWT，claims 示例：

```json
{
  "iss": "https://auth.example.com",
  "sub": "hansin",
  "aud": "https://mcp.example.com/mcp",
  "client_id": "ade90c7c2824000",
  "scope": "openid profile email",
  "sid": "...",
  "iat": 1796194012,
  "exp": 1796194912,
  "jti": "..."
}
```

- `aud` 是客户端在授权时申请的 `resource`；没有 `resource` 时为 `client_id`
- MCP server 用它自己的 `resource` URI 校验 `aud`，再验签（`/jwks`）或调 introspection

## MCP server 侧要做的

本服务只做授权服务器，MCP server 还需要：

1. 未认证请求返回 401，并带资源元数据地址：

   ```http
   HTTP/1.1 401 Unauthorized
   WWW-Authenticate: Bearer resource_metadata="https://mcp.example.com/.well-known/oauth-protected-resource"
   ```

2. 暴露 `/.well-known/oauth-protected-resource`（RFC 9728）：

   ```json
   {
     "resource": "https://mcp.example.com/mcp",
     "authorization_servers": ["https://auth.example.com"],
     "scopes_supported": ["openid", "profile", "email"]
   }
   ```

3. 校验访问令牌：验签（`https://auth.example.com/jwks`）并检查 `aud` 等于自己的 resource URI，
   或者用**机密客户端**调 `POST /oauth/introspect`：

   ```bash
   curl -u "<client_id>:<client_secret>" -d token=<access_token> \
     https://auth.example.com/oauth/introspect
   ```

## 注册策略与访问控制

- 开放注册，按 IP 限流（30 次/小时）
- 只允许 `authorization_code`（+ 可选 `refresh_token`）与 `response_types=["code"]`
- redirect_uri 必须是 https；`http` 只允许 `localhost` / `127.0.0.1` / `[::1]`
- 动态注册的客户端归平台账号（不与某个组织绑定），组织权限挂在 **resource** 上

### 资源 → 组织的访问控制

受保护的 resource（集群、内部 API）通过平台管理员接口绑定到一个组织：

```bash
# 绑定（平台管理员 token）
curl -X PUT https://auth.example.com/v2/admin/resources \
  -H "Authorization: Bearer <admin>" -H 'Content-Type: application/json' \
  -d '{"resource":"https://cluster.mcp.dustlight.cn/mcp","group_id":200051}'

# 查询 / 删除
curl https://auth.example.com/v2/admin/resources
curl -X DELETE "https://auth.example.com/v2/admin/resources?resource=https%3A%2F%2F..."
```

授权和换码时服务端会检查：

- 请求里每个 `resource` 如果有映射，用户必须是对应组织的 owner 或 member，否则
  `error=access_denied&error_description=you are not a member of the organization that owns <resource>`
- 没有映射的 resource 视为公开
- 平台管理员不受限
- `client_credentials` 无法绑定用户，访问受限 resource 时直接拒绝

生产环境已绑定：

```
https://cluster.mcp.dustlight.cn/mcp  ->  200051 (dustlight-cloud)
```

客户端归属只用于"谁能管理这个应用"，不参与授权判定。
