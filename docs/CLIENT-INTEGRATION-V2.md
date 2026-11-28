# 应用接入 v2 指南（给客户端/应用方）

## 一、端点（把 v1 的 api.dustlight.cn 换成 auth.dustlight.cn）

| 用途 | URL |
| --- | --- |
| Discovery | `https://auth.dustlight.cn/.well-known/openid-configuration` |
| 授权 | `https://auth.dustlight.cn/oauth/authorize` |
| 换令牌 | `https://auth.dustlight.cn/oauth/token` |
| UserInfo | `https://auth.dustlight.cn/userinfo` |
| JWKS | `https://auth.dustlight.cn/jwks` |
| 撤销 | `https://auth.dustlight.cn/oauth/revoke` |
| 自省 | `https://auth.dustlight.cn/oauth/introspect` |
| 登出（RP 发起） | `https://auth.dustlight.cn/oauth/logout` |

`client_id` 与 `client_secret` **不变**（已从 v1 原样迁移）。

## 二、必须知道的四处变化

1. **`sub` 变成用户 ID**，不再是用户名。要用用户名展示请读 `preferred_username`。
2. **PKCE 强制**：公共客户端（SPA / 移动端）必须带 `code_challenge` + `code_challenge_method=S256`，换令牌时带 `code_verifier`。
3. **令牌是不透明字符串**（不是 JWT）：不要本地解析，用 `/userinfo` 或 `/oauth/introspect`；验证 id_token 用 `/jwks`（RS256，带 `kid`）。
4. **authorize 的交互是两步**：`GET /oauth/authorize` 返回是否需要同意（或 302 带 code），需要同意时 `POST /oauth/authorize` 提交 `{"approved": true}`（表单场景返回 302 / `form_post`）。

## 三、最小可用流程（授权码 + PKCE）

```python
import base64, hashlib, os, secrets, urllib.parse, urllib.request

AUTH = "https://auth.dustlight.cn"
CLIENT_ID = "<你的 client_id>"
REDIRECT = "https://your-app/callback"

verifier = base64.urlsafe_b64encode(os.urandom(32)).decode().rstrip("=")
challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).decode().rstrip("=")
state = secrets.token_urlsafe(16)

url = f"{AUTH}/oauth/authorize?" + urllib.parse.urlencode({
    "client_id": CLIENT_ID, "response_type": "code", "redirect_uri": REDIRECT,
    "scope": "openid profile email", "state": state,
    "code_challenge": challenge, "code_challenge_method": "S256",
})
print("打开浏览器:", url)

# 回调拿到 code 后：
code = "<callback 里的 code>"
body = urllib.parse.urlencode({
    "grant_type": "authorization_code", "code": code, "redirect_uri": REDIRECT,
    "code_verifier": verifier, "client_id": CLIENT_ID,
}).encode()
tokens = urllib.request.urlopen(urllib.request.Request(
    f"{AUTH}/oauth/token", data=body,
    headers={"Content-Type": "application/x-www-form-urlencoded"}, method="POST")).read()
```

机密客户端换令牌时用 `client_secret_basic`（`Authorization: Basic base64(client_id:secret)`）或 `client_secret_post`，可以不带 PKCE。

## 四、刷新与登出

- 刷新：`grant_type=refresh_token`，refresh token 会**轮换**，务必保存新的那个；
- 登出：`GET /oauth/logout?id_token_hint=<id_token>&post_logout_redirect_uri=<已注册地址>&state=...`。

## 五、自检清单

1. `/.well-known/openid-configuration` 能打开，`issuer` 是 `https://auth.dustlight.cn`；
2. 授权跳转带 `state`，回调校验 `state`；
3. 换到的 id_token 能用 `/jwks` 验签（RS256 + `kid`）；
4. `/userinfo` 返回 `sub`（用户 ID）、`preferred_username`、`email`；
5. refresh token 轮换后旧 token 立即失效（会被拒）；
6. 登出后 `/userinfo` 返回 401。

## 六、常见问题

| 现象 | 原因 |
| --- | --- |
| `invalid_request: PKCE required` | 公共客户端没带 `code_challenge`（或用了 `plain`） |
| `invalid_grant` 换码失败 | `redirect_uri` 与注册值不完全一致，或授权码已用过（一次性） |
| `401 invalid_token` | access token 过期：用 refresh token 换新的，或重新走授权 |
| `invalid_scope` | 请求了应用未注册的 scope |
| id_token 验签失败 | 用 `kid` 匹配 `/jwks` 的键；算法固定 RS256 |
## 七、一键自检

上面的清单已经做成脚本，输入 client 信息就能跑：

```bash
# 公共客户端（PKCE）
python3 v2/server/tests/client_check.py https://auth.dustlight.cn <client_id> https://your-app/callback

# 机密客户端（带 secret，走 client_secret_basic）
python3 v2/server/tests/client_check.py https://auth.dustlight.cn <client_id> https://your-app/callback <client_secret>
```

它会真实走一遍：discovery → 登录 → 授权码 + PKCE → 换令牌 → 用 JWKS 验 id_token → userinfo → refresh 轮换，共 15 项，任何一项不符合接入要求就会红。

实测结果：公共客户端 15/15、机密客户端 15/15。