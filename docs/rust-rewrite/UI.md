# 前端（auth-ui）联调、构建与部署

现有前端是 **Vue 2.7 + Quasar 1.22 + vue-i18n 8 + webpack 4（@quasar/app 2）**，仓库里只有源码，
没有提交 `dist/` 和 `package-lock.json`。本文记录如何把它构建出来、接到 Rust 后端，以及后续现代化计划。

## 1. 与后端的对接方式

两种都支持：

| 方式 | 前端 `host` 配置 | 需要后端做什么 |
| --- | --- | --- |
| **同源反代（推荐）** | `API_HOST=""`（相对路径） | nginx 把 `/v1/`、`/.well-known/`、`/realms/` 反代到 auth-server |
| 跨域直连 | `API_HOST="https://api.example.com"` | 后端 CORS 已按「回显 Origin + allow credentials」实现 |

同源反代下，后端生成的 `avatar`/`logo`/`issuer` 等绝对 URL 会取自请求头，因此代理必须保留端口：

```nginx
proxy_set_header Host $http_host;              # 注意不是 $host，$host 会丢端口
proxy_set_header X-Forwarded-Proto $scheme;
proxy_set_header X-Forwarded-Host $http_host;
```

并且**不要**给 auth-server 设置 `AUTH_PUBLIC_URL`（设置了就会覆盖请求推导，头像/issuer 会指向内网域名）。

## 2. 构建

老工具链对 Node 版本敏感，实测可用的是 **Node 16**（Node 17+ 的 OpenSSL 3 会打断 webpack 4）：

```bash
cd auth-ui
npm install --no-audit --no-fund --legacy-peer-deps     # 仓库没有 package-lock.json
# 生成的 SDK 是 file: 依赖，源码位于 auth-client-axios/ 下，TS 解析不到 axios，
# 因此先打成 tarball 再装进 node_modules（不改 package.json）：
(cd ../auth-client-axios && npm pack --silent)
npm install --no-save "../auth-client-axios/$(ls -t ../auth-client-axios/dustlight-auth-client-axios-*.tgz | head -1)"

API_HOST="" RECAPTCHA_KEY="" npm run build              # 产物：dist/spa
```

两个构建期变量：

| 变量 | 作用 |
| --- | --- |
| `API_HOST` | API 基地址；`""` 表示同源相对路径，默认 `https://api.dustlight.cn` |
| `RECAPTCHA_KEY` | reCAPTCHA site key；`""` 表示不渲染人机校验组件（服务端 `auth.captcha.enabled=false` 时用） |

`RECAPTCHA_KEY=""` 的降级逻辑在 `src/components/common/ReCaptcha.vue`：不渲染 Google 组件，
直接向 `v-model` 写入空串，登录/注册/改绑等页面照常提交。配置了 key 时行为不变。

## 3. 部署

`rust/deploy/k8s/auth-ui.yaml`：nginx 容器挂载 PVC 里的 `auth/auth-ui` 目录（`root` 指向 `dist/spa`），
并把 API 路径反代到 `auth-rust` 服务；Service 用 NodePort 暴露（示例 `30702`）。

> 挂载点是 `auth-ui` 目录而不是 `dist/spa`：`quasar build` 会删除并重建 `dist/spa`，
> 若 subPath 直接指向该目录，重建后容器内会看到空目录（403）。

```bash
kubectl -n agent apply -f rust/deploy/k8s/auth-ui.yaml
open http://<node-ip>:30702
```

集群里当前的地址：`http://192.168.199.99:30702`（node-2/node-3 同端口）。

## 4. 浏览器级验证（CDP）

`rust/tests/ui_cdp.mjs` 用真实浏览器（headless Edge/Chrome + DevTools Protocol）登录并走完主要页面，
用来兜住「构建产物里 API 地址/验证码配置不对」这类只有浏览器才能发现的问题：

```bash
# 1. 起一个带调试端口的浏览器（独立 profile，不影响日常浏览器）
msedge --headless=new --remote-debugging-port=9222 --user-data-dir=%TEMP%\auth-cdp about:blank

# 2. 跑测试（默认 root/123456，截图输出到 cdp-shots/）
node rust/tests/ui_cdp.mjs http://192.168.199.99:30702 root 123456 cdp-shots
```

检查项：登录页不加载 reCAPTCHA、登录后 `localStorage.token` 存在、四个主页面正常渲染、
页面 API 无 5xx、无非预期控制台错误（头像/Logo 的 404 属于正常回退，已忽略）。

### 踩过的两个构建坑（务必注意）

1. **`build.env` 会被 Quasar 自动 `JSON.stringify`**：`quasar.conf.js` 里要传**原始字符串**
   （`API_HOST: process.env.API_HOST || ''`），再手动 stringify 会得到字面量 `""`，
   于是 `recaptchaKey` 变成两个引号字符、`basePath` 变成 `""`，登录请求直接发不出去。
2. **`ReCaptcha.vue` 的 `meta.script` 会无条件注入 Google 脚本**：即使没有 site key 也会加载
   `recaptcha.net` 并创建空 key 的隐藏 iframe。已删除该 `meta` 块，改为由 `vue-recaptcha`
   在真正渲染组件时自行加载；无 key 时组件不渲染、直接发出 `no-captcha` 哨兵值。

## 5. 已知限制

1. 仓库缺少 `package-lock.json`，`npm install` 会解析到较新的 minor 版本（当前 quasar 1.22.10）。
2. `@quasar/app` 2.x + webpack 4 已停止维护，Node 18+ 需要 `--openssl-legacy-provider`，不建议。
3. Vue 2 已 EOL（npm 会告警），但没有安全问题阻断当前使用。
4. 前端只做了 HTTP 级联调（`tests/api_compat.py` 覆盖了 UI 会发的全部请求），未做浏览器端自动化。

## 6. 后续现代化计划（第二版，按需）

用户已确认：前端可以按需重构，**功能不能丢、风格不要变化太大**。计划如下：

| 维度 | 现状 | 目标 | 说明 |
| --- | --- | --- | --- |
| 框架 | Vue 2.7 | Vue 3.5 | Options API 基本可平移；`beforeDestroy`→`beforeUnmount`、`$listeners`、filters 需替换 |
| UI 库 | Quasar 1.22 | Quasar 2.x | 同为 Material Design，视觉几乎一致 |
| 构建 | webpack 4 | Vite（@quasar/app-vite 2） | 构建时间从分钟级降到秒级，去掉 Node 版本坑 |
| i18n | vue-i18n 8 | vue-i18n 10/11 | `src/i18n/{zh-hans,en-us}` 文案原样复用 |
| 路由 | vue-router 3 | vue-router 4 | 路由表原样复用（`src/router/routes.ts`） |
| 人机校验 | vue-recaptcha 1.x | 保留可插拔实现 | 支持关闭（同上 `RECAPTCHA_KEY=""`） |

迁移方式（保证「风格不变、功能不丢」）：

1. 新建 `auth-ui-next/`，与旧 `auth-ui/` 并存，同一后端；
2. 按页面逐个迁移，顺序：布局/菜单 → 登录注册 → 个人中心 → 用户/应用列表 → 详情与编辑 → 授权页；
3. 每迁完一页，用同一账号数据在新旧两版截图对比（布局、间距、配色、文案、交互路径）；
4. 全部页面通过后切流，旧版保留一个版本周期作为回退；
5. 期间 `tests/api_compat.py` 继续作为接口契约的回归基线。