# v1 下线清单（dustlight 命名空间）

## 一、现存 v1 资源（截至 2026-11-28）

| 类型 | 名称 | 说明 |
| --- | --- | --- |
| Deployment | `auth-service-auth-service` | 镜像 `dustlightcn/auth-service:1.2.0-alpha-3`，2 副本 |
| StatefulSet | `auth-database-auth-service` | MySQL 8.0.44，PVC `mysql-data-...` 10Gi，385 天 |
| StatefulSet | `auth-cache-auth-service` | Redis 8.2.3，PVC `cache-data-...` 10Gi，385 天 |
| Service | `auth-service-auth-service` / `auth-database-...` / `auth-cache-...` | ClusterIP |
| Ingress | `auth-service-auth-service` | `api.dustlight.cn`，证书 `auth-api`（CN=api.dustlight.cn，2027-02-22 到期） |
| ConfigMap | `auth-service-config-auth-service`、`auth-database-config-auth-service` | 含 JWT 密钥、COS/SMTP/SMS 凭据（**明文**） |
| Secret | `auth-api` | v1 的 TLS 证书 |

## 二、下线前检查（必须全绿才可下线）

1. **流量归零**：确认所有应用已切到 `https://auth.dustlight.cn`
   ```bash
   # 观察 v1 ingress 的请求量（无监控时用应用侧错误率 + 抽样日志代替）
   kubectl -n dustlight logs deploy/auth-service-auth-service --since=1h | grep -c "POST /v1/token"
   ```
2. **无新令牌签发**：v1 的 `/v1/token` 在最近一小时内没有新请求（同上）
3. **v2 侧指标正常**：登录成功率、5xx 比例、`/oauth/token` 延迟
4. **数据一致性**：v2 的 `users` / `apps` / `groups` 与 v1 一致（切换后新增用户只在 v2）
5. **备份可用**：`auth-backup` 最近一次成功，且做过恢复演练
6. **通知完成**：应用方与用户已知晓需要重新登录

## 三、下线步骤

```bash
# 1. 缩容到 0（保留资源，便于快速回滚）
kubectl -n dustlight scale deploy/auth-service-auth-service --replicas=0

# 2. 观察 24 小时：确认没有应用报错、没有用户反馈
# 3. 删除 ingress（域名 api.dustlight.cn 停止对外）
kubectl -n dustlight delete ingress auth-service-auth-service

# 4. 再观察 7 天，确认无回滚需求后删除计算资源（PVC 保留）
kubectl -n dustlight delete deploy/auth-service-auth-service
kubectl -n dustlight delete sts auth-database-auth-service auth-cache-auth-service

# 5. 数据保留 30 天后再删除 PVC（MySQL 数据是最后的回滚依据）
kubectl -n dustlight delete pvc mysql-data-auth-database-auth-service-0 cache-data-auth-cache-auth-service-0
```

## 四、回滚（下线后 30 天内有效）

```bash
kubectl -n dustlight scale deploy/auth-service-auth-service --replicas=2
# MySQL/Redis 的 StatefulSet 若已删除，先重建再挂回原 PVC：
#   mysql-data-auth-database-auth-service-0 / cache-data-auth-cache-auth-service-0
```

## 五、清理时的注意点

- `auth-service-config-auth-service` 里有**明文**的 SMTP 密码、COS SecretKey、腾讯云短信密钥：下线时一起删除，v2 侧已改为 Secret + 环境变量注入；
- `auth-api` 证书是 `api.dustlight.cn` 专用，v2 使用自己的 `auth-dustlight-tls`（lego 续期），两者不要混用；
- v1 的 55 个用户与 109 个应用已经完整迁移（client_id 保留），下线不影响 v2 的登录与授权。