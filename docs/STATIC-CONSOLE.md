# 前端静态部署（CDN + 对象存储）

v2 的控制台是纯静态 SPA，后端是纯 API。两者可以同域（默认，nginx 一起发），也可以分开：
控制台放对象存储 + CDN，API 留在 `auth.dustlight.cn`。

## 运行机制

控制台启动时读取 `config.js`：

```js
window.__AUTH_CONFIG__ = { apiBase: "https://auth.dustlight.cn", router: "hash" };
```

- `apiBase` 为空 = 同域部署（相对路径 `/v2/...`）
- `apiBase` 非空 = 所有 API 调用、`/v2/openapi.json`、头像/图标等媒体 URL 都指向该地址
- `router: "hash"` = 使用 hash 路由。静态托管没有 404→index.html 的兜底，hash 路由可以避免深链接 404；
  若 CDN 配了"错误页回源 index.html"，可省略改成 history 路由

## 构建

```bash
cd v2/web
npx vite build --base=/console-v2/     # 部署在子路径时用子路径；独立域名用 --base=/
```

产物在 `dist/`：`index.html`、`assets/*`、`config.js`（`public/config.js` 的默认版本会被上传脚本覆盖）。

## 上传

```bash
AUTH_S3_ACCESS_KEY=... AUTH_S3_SECRET_KEY=... AUTH_S3_REGION=ap-guangzhou \
  python3 v2/tools/upload_console.py dist console-v2/ https://auth.dustlight.cn hash
```

脚本用 SigV4 逐个 PUT，自动带 `Content-Type` 与缓存头：

| 文件 | Cache-Control |
| --- | --- |
| `*.html`、`config.js` | `no-cache` |
| `assets/*` | `public, max-age=31536000, immutable` |

## CDN 注意事项

1. `index.html` 与 `config.js` 必须**不缓存**（或每次发布会刷新 CDN 缓存），否则用户会一直加载旧版本
2. 静态托管的深链接需要"404 → index.html"，否则请用 `router: "hash"`
3. 对象存储桶需要允许 CDN 回源读取；如果桶是私有的，用 CDN 的回源鉴权
4. 发布后建议验证：`curl -I https://<cdn>/console-v2/` 的 `Content-Type: text/html`，以及
   `curl https://<cdn>/console-v2/config.js` 返回的 `apiBase` 正确

## 已完成的验证（2026-11-30）

把控制台发布到 v1 同一个桶（`auth-1251585190`）的 `console-v2/` 前缀，经 `accounts.dustlight.cn`
CDN 访问：

```
GET https://accounts.dustlight.cn/console-v2/config.js
  -> window.__AUTH_CONFIG__ = { apiBase: "https://auth.dustlight.cn", router: "hash" }
登录（真实账号）-> #/ 个人信息页渲染成功
站点图标 https://auth.dustlight.cn/v2/site/icon 自然宽度 > 0
浏览器异常 0，CORS 预检 200
```

## 切换成"只有服务端"的 auth.dustlight.cn

1. 控制台发布到 CDN（例如 `accounts.dustlight.cn` 根路径，替换 v1 的 auth-ui）
2. `api.dustlight.cn`/`auth.dustlight.cn` 的 Ingress 只保留 API 路径：
   `/v2/`、`/oauth/`、`/.well-known/`、`/jwks`、`/readyz`、`/healthz`
3. 旧的 `/login` 链接加 302 跳到控制台域名
4. 服务端设置 `AUTH_CORS_ORIGINS=https://accounts.dustlight.cn`（逗号分隔），重新滚动
5. 验证：控制台登录、OAuth 授权、头像/图标、API 文档页

同域 nginx 部署仍然可用（不传 `apiBase` 即可），这套改动对现有部署没有行为变化。
## 生产拓扑（2026-11-30 切换后）

| 域名 | 现在指向 | 说明 |
| --- | --- | --- |
| `accounts.dustlight.cn` | 腾讯 CDN → COS 桶 `auth-1251585190`（根路径） | 控制台静态站，替换了 v1 的 auth-ui |
| `api.dustlight.cn` | Ingress → `auth-v2-auth-server` | v2 API，替换了 v1 服务 |
| `auth.dustlight.cn` | Ingress → `auth-v2-auth-server` | 只保留 API；`/login` 等旧路径 302 到控制台 |

控制台的 `config.js`：

```js
window.__AUTH_CONFIG__ = { apiBase: "https://api.dustlight.cn" };
```

静态部署用 history 路由（CDN 已把 404 回源到 `index.html`，深层链接可用）。

## 实施要点

- 服务端新增 `AUTH_CONSOLE_URL`，`GET /`、`/login`、`/register`、`/forgot-password`、`/reset-password` 会 302 到控制台，保留旧书签
- Helm 新增 `web.enabled`、`ingress.serveWeb`、`ingress.acmeService`、`server.consoleUrl`
  - `web.enabled=false` 时不再部署控制台容器与对应的 Service/HPA
  - `ingress.serveWeb=false` 时 `/` 直接指向 API
- 前端改为**启动时加载** `config.js`（`src/config.ts`），不再依赖 `<script>` 顺序；`apiBase` 在运行时注入
- 媒体 URL（头像、组织/应用图标、站点图标）统一经过 `asset()` 前缀，静态部署下指向 API 域名

## 切换步骤（已执行）

```bash
# 1. 控制台发布到 CDN 根路径
AUTH_S3_ACCESS_KEY=... AUTH_S3_SECRET_KEY=... \
  python3 v2/tools/upload_console.py dist "" https://api.dustlight.cn

# 2. api.dustlight.cn 的 Ingress 后端改为 v2
kubectl -n dustlight patch ingress auth-service-auth-service --type merge -p '...'

# 3. 通过 Helm 让 auth.dustlight.cn 只留 API，并移除控制台容器
helm upgrade auth-v2 ... --set web.enabled=false --set ingress.serveWeb=false \
  --set server.consoleUrl=https://accounts.dustlight.cn --set ingress.acmeService=lego-auth

# 4. 清理 CDN 上 /login 的旧缓存
#    （用腾讯云 CDN PurgeUrlsCache 接口，或控制台刷新）
```

## 验证结果

```
https://auth.dustlight.cn/readyz          200
https://auth.dustlight.cn/v2/auth/config 200
https://api.dustlight.cn/readyz          200
https://accounts.dustlight.cn/login      200（v2 控制台）
https://auth.dustlight.cn/login         302 -> https://accounts.dustlight.cn/login
浏览器：真实账号在 accounts 域登录成功，/ 个人信息页渲染，站点图标来自 api 域且加载成功，0 异常
```

## 回滚

- `api.dustlight.cn`：把 Ingress 后端改回 `auth-service-auth-service:80`（v1 服务仍在运行，未删）
- 控制台：把 `web.enabled=true`、`ingress.serveWeb=true` 重新 helm upgrade，并把 CDN 根路径发布回 v1 的构建产物