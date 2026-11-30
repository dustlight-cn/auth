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