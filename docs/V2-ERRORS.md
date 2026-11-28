# 错误处理与凭证失效

## 1. 之前的问题

- 页面里到处是 `Notify.create({ type: "negative", message: error.message })`，用户只看到
  `Unauthorized`、`Input invalid` 这种英文短语，不知道发生了什么、该怎么办；
- **凭证失效不会重新登录**：接口在缺 token / token 过期时返回的是 **403**（v1 的历史行为），
  前端只按 401 处理，所以令牌过期后页面一直空白或一直报错；
- 刷新令牌存在但没有被用起来，access token 15 分钟就过期；
- 后台服务重启、网关 502 时，前端拿到的是 HTML，被当成 JSON 解析失败，提示是乱的。

## 2. 现在的分层

```
后端  统一错误信封 {code,message,details} + 正确的 HTTP 状态 + x-request-id + WWW-Authenticate
api.ts  把任何失败归类（network/unauthorized/forbidden/notFound/conflict/validation/rateLimited/server/unknown）
errors.ts 把分类翻译成中文/英文标题 + 业务提示 + 请求编号，统一弹通知
main.ts  全局兜底：Vue 渲染异常、未处理的 Promise 拒绝都进同一个提示
```

### 后端

| 场景 | 之前 | 现在 |
| --- | --- | --- |
| 缺 token / token 无效 | 403 | **401** + `WWW-Authenticate: Bearer error="invalid_token"` |
| 用户已被删除 | 403（含混） | 401，`details: User no longer exists` |
| 方法不允许（405） | 空响应 | `{code:1000, details:"method not allowed"}` |
| panic | 连接被重置 | JSON 500 + 日志 |
| 每个响应 | 无追踪 | `x-request-id` 响应头（前端展示给用户） |

### 前端

- **401 自动刷新**：先拿 refresh token 换新 access token，再重放原请求（单飞，多个并发
  401 只刷新一次）；刷新成功用户完全无感；
- **刷新失败**：清空会话并硬跳转 `/login?reason=expired&redirect=…`，登录页显示
  「你的登录已过期，请重新登录后继续」；
- **网络错误**：提示「无法连接服务器…」，带「重试」按钮；
- **5xx**：提示「服务器异常」，附请求编号方便排查；
- **业务码提示**：1005 验证码错误 / 1006 图形验证码错误 / 3002 用户名被占用 /
  2002 用户不存在 / 9000 太频繁…；
- **登录页 401 特判**为「用户名或密码错误」，不再显示"登录已失效"。

## 3. 验证（CDP 实测）

```
A. 只把 access token 改坏（refresh token 仍有效），打开 /security
   → 页面正常渲染"安全"，localStorage 里的 token 已被替换（静默刷新成功）
B. 同时删掉 refresh token，打开 /security
   → 跳转 /login?reason=expired&redirect=...，页面显示"你的登录已过期，请重新登录后继续。"
C. 登录页输错密码
   → 提示"用户名或密码错误"（而不是"登录已失效"）
```

接口回归：smoke 40 / OIDC 36 / admin 21 / settings 16 / password 13 / captcha 12，全绿。

## 4. 约定（后续开发）

1. 页面里只允许 `showError(error)`，不允许自己拼 `Notify.create` 显示错误；
2. 新增接口错误码时，在 `errors.ts` 的 `CODE_HINTS` 里补一条中文提示；
3. 任何需要"重新登录"的情况一律返回 401，不要用 403 表达"没登录"；
4. 服务端的 `details` 保持英文（给日志和排查用），展示层负责翻译。