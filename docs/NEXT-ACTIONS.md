# 待你确认的五件事（附现成命令）

> 每件事都写清：影响面、执行命令、验证方式、回滚。确认后我直接执行。

## 1. 改 root 密码

影响：当前 `root/123456` 是公开的弱口令，服务启动日志一直在告警。

方式 A（推荐，你自己操作）：控制台 → 安全 → 修改密码。

方式 B（给我新密码，我用接口改）：

```bash
curl -X PUT https://auth.dustlight.cn/v2/me/password \
  -H "Authorization: Bearer <root 的 access_token>" \
  -H "Content-Type: application/json" \
  -d '{"old_password":"123456","new_password":"<新密码>"}'
```

验证：旧密码登录 401、新密码 200；日志不再出现 root still uses the seeded password。

## 2. 真实客户端 IP 透传

影响：现在 traefik 把上游地址写进 x-forwarded-for，限流只能按同一个桶处理，因此按 IP 限流默认关闭（AUTH_TRUSTED_PROXY 未启用）。

做法一：在 traefik 上信任入口 nginx，让真实 IP 进入 x-forwarded-for。
做法二：不改 traefik，直接在入口 nginx 用 limit_req 限流（集群内只保留按账号限流）。

启用（做法一完成后）：

```bash
kubectl -n dustlight set env deploy/auth-v2-auth-server AUTH_TRUSTED_PROXY=1
kubectl -n dustlight rollout status deploy/auth-v2-auth-server
```

验证：连续请求触发 429；不同来源 IP 互不影响。

## 3. 切换（应用指向新域名）

影响：各应用回调地址要改成 https://auth.dustlight.cn，用户会重新登录一次。

步骤（详见 CUTOVER-V2.md）：

1. 通知各应用负责人准备改回调地址；
2. 逐应用在控制台更新 redirect_uri（或直接改库）；
3. 应用侧验证 OIDC 登录；
4. 观察 24 小时错误率。

回滚：把应用回调改回 api.dustlight.cn（v1 仍在运行）。

## 4. 真实短信与邮件凭据

影响：现在短信/邮件走开发模式（验证码只落在日志/响应里），生产要靠真实通道。

短信：把腾讯云密钥写进环境变量并开启，

```bash
kubectl -n dustlight set env deploy/auth-v2-auth-server \
  AUTH_SMS_ENABLED=1 AUTH_SMS_SECRET_ID=<id> AUTH_SMS_SECRET_KEY=<key>
```

邮件：AUTH_MAIL_MODE=smtp + AUTH_SMTP_*（Exmail）。

验证：POST /v2/auth/phone/code 返回 {"sent":true} 且手机收到短信；邮箱找回能收到邮件。

## 5. v1 下线

影响：api.dustlight.cn 停止服务；v1 的 MySQL/Redis PVC 可保留一段时间做冷备。

步骤（详见 V1-DECOMMISSION.md）：

```bash
# 1) 先停流量
kubectl -n dustlight scale deploy/auth-service-auth-service --replicas=0
# 2) 观察一周无异常后再删资源
kubectl -n dustlight delete ingress auth-service-auth-service
kubectl -n dustlight delete deploy auth-service-auth-service
kubectl -n dustlight delete sts auth-cache-auth-service auth-database-auth-service
kubectl -n dustlight delete svc auth-cache-auth-service auth-database-auth-service auth-service-auth-service
# 3) PVC 与配置最后处理（含明文凭据的 ConfigMap 必须删）
```

回滚：v1 镜像与 PVC 保留期间可随时把 replicas 拉回 2。

### 影响面（实测）

```
应用总数        109
有回调地址      30   真正走 OIDC 的应用
回调仍指向 v1    1   直播客户端的 Swagger UI 回调
```

大部分应用只需改代码里的授权端点/issuer，不必改回调地址。
