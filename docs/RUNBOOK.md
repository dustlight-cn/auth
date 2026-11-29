# 运维手册（auth v2 @ dustlight）

## 0. 速查

| 项 | 值 |
| --- | --- |
| 访问地址 | `https://auth.dustlight.cn`（ingress → traefik → web/server） |
| 命名空间 | `dustlight` |
| Helm release | `auth-v2`，chart `v2/deploy/helm/auth` |
| 工作负载 | `auth-v2-auth-server`(2) · `auth-v2-auth-web`(2) · `auth-v2-auth-postgres` · `auth-v2-auth-redis` |
| 测试实例 | `auth-v2-test`、`auth-v2-captcha`（独立库 `auth_test`，仅集群内） |
| 镜像构建 | 集群内 kaniko → `img-import` 导入 k3s（`imagePullPolicy: Never`） |

## 1. 日常发布

```bash
# 1) 构建（kaniko Pod，见 v2/deploy/build-images.sh）
kubectl -n agent apply -f v2/deploy/k8s/kaniko-server.yaml
kubectl -n agent exec deploy/img-import -- /usr/local/bin/k3s ctr -n k8s.io images import /workspace/images/auth-server.tar

# 2) 滚动更新
kubectl -n dustlight rollout restart deploy/auth-v2-auth-server
kubectl -n dustlight rollout status deploy/auth-v2-auth-server --timeout=180s

# 3) 验证
curl -s https://auth.dustlight.cn/readyz
bash v2/server/tests/sweep.sh          # 在 devbox 里跑
```

Helm 参数有变更时（探针、副本、HPA）：

```bash
helm upgrade auth-v2 v2/deploy/helm/auth -n dustlight \
  -f v2/deploy/helm/values-dustlight.yaml \
  --set autoscaling.enabled=true --set server.publicURL=https://auth.dustlight.cn \
  --set ingress.enabled=false --set web.service.type=ClusterIP --set web.service.nodePort=null
```

## 2. 回滚

```bash
# 镜像回滚：重新导入上一个 tar 后 rollout restart
# 配置回滚：
helm -n dustlight history auth-v2
helm -n dustlight rollback auth-v2 <REVISION>
# 数据回滚：见第 4 节恢复流程
```

## 3. 测试

```bash
bash v2/server/tests/sweep.sh        # smoke/admin_files/settings/password_reset/oidc/phone/security/captcha
# 期望：SWEEP: all suites passed（152 项）
```

单客户端接入自检：

```bash
python3 v2/server/tests/client_check.py https://auth.dustlight.cn <client_id> <redirect_uri> [secret]
```

## 4. 备份与恢复

| 环节 | 位置 |
| --- | --- |
| 每日本地备份 | 节点 `/var/lib/auth-backups`（保留 7 份） |
| 每日加密上云 | COS `auth-backups/auth-*.dump.enc` + 指针 `latest.dump.enc`（AES-256-GCM） |
| 密钥 | Secret `auth-backup-key`（key 为 64 位 hex） |
| 月度演练 | `CronJob auth-restore-drill`，自动恢复到临时库并核对行数 |

手动恢复：

```bash
kubectl -n dustlight delete pod restore-drill-offsite --ignore-not-found
kubectl -n dustlight apply -f v2/deploy/k8s/restore-drill-offsite.yaml
kubectl -n dustlight logs pod/restore-drill-offsite
```

## 5. 证书

| 环节 | 说明 |
| --- | --- |
| 签发 | lego（`v2/deploy/k8s/lego-auth.yaml`），HTTP-01，证书存 `/var/lib/lego-auth` |
| 续期 | `CronJob auth-cert-renew`（每月 1 日 03:17），续期后自动更新 Secret `auth-dustlight-tls` |
| 到期检查 | `CronJob auth-cert-check`（每日 06:41），剩余 <14 天则 Job 失败 |

手动续期：`kubectl -n dustlight create job --from=cronjob/auth-cert-renew cert-renew-manual`

## 6. 定时任务一览

| 任务 | 频率 | 失败含义 |
| --- | --- | --- |
| `auth-backup` | 02:23 每日 | 备份失败 |
| `auth-cert-renew` | 1 日 03:17 | 续期失败 |
| `auth-restore-drill` | 3 日 04:13 | **备份不可恢复** |
| `auth-sweep` | 05:37 每日 | 功能回归 |
| `auth-cert-check` | 06:41 每日 | 证书将过期 |

集群没有 Prometheus，告警面就是"Job 失败"，接告警平台时监听这些 CronJob 的 Job 状态即可。

## 6.5 单节点依赖（重要）

`dustlight` 里 v2 的所有工作负载都固定在 **node-3**（`nodeSelector: kubernetes.io/hostname: node-3`）。这是有意为之，代价需要知情：

| 依赖点 | 为什么在 node-3 | node-3 不可用时会怎样 |
| --- | --- | --- |
| 镜像 | 构建后只在 node-3 导入 k3s（`imagePullPolicy: Never`） | 其他节点拉不到镜像，Pod 起不来 |
| 证书文件 | lego 证书目录是 hostPath `/var/lib/lego-auth` | Secret 仍在，证书不受影响；但续期需要该目录 |
| 本地备份 | `/var/lib/auth-backups` 保留最近 7 份 | 最近本地备份丢失；COS 上的加密备份不受影响 |

**如果 node-3 宕机**，恢复顺序：

1. 在可用节点上用 kaniko 重建镜像（`v2/deploy/build-images.sh` 改 nodeSelector），或把工作负载的 nodeSelector 指向新节点；
2. 用 COS 上的加密备份恢复数据库（流程见 `v2/deploy/k8s/restore-drill-offsite.yaml`）；
3. 证书：Secret `auth-dustlight-tls` 已存在即可继续服务；续期前需把证书目录放到新节点，或用 lego 重新签发一次（注意 LE 频率限制）。

**中期建议**：把镜像推到 registry（见 `CI-SETUP.md` 的 GitLab Registry 方案），即可去掉 `imagePullPolicy: Never` 与节点绑定，实现多节点容灾。

## 7. 故障排查

| 现象 | 先看什么 |
| --- | --- |
| 502 / 503 | `kubectl -n dustlight get pods`；`/readyz` 返回体里 `database`/`redis` 哪个 false |
| 登录 429 | 该账号 5 分钟内失败超 10 次；或入口 IP 限流（默认关闭） |
| 证书告警 | `kubectl -n dustlight get secret auth-dustlight-tls`；`auth-cert-check` 日志 |
| 磁盘/备份异常 | 节点 `/var/lib/auth-backups`；`auth-backup` 最近一次 Job |
| 数据异常 | 直接用 `auth-restore-drill` 的产物核对；必要时按第 4 节恢复 |

## 8. 常见变更

- **改站点名/图标**：控制台「平台设置」，或 `PATCH /v2/admin/settings`、`PUT /v2/admin/site-icon`
- **加平台管理员**：`INSERT INTO platform_admins(user_id) VALUES (<uid>)`
- **轮换 COS/SMTP/短信凭据**：改对应 Secret（`cos-credentials` / SMTP / `auth-backup-key`）后 `rollout restart`
- **关闭注册**：`PATCH /v2/admin/settings {"allow_registration":false}`

## 9. 文档索引

`docs/V2-PARITY-FULL.md` · `CUTOVER-V2.md` · `V1-DECOMMISSION.md` · `CLIENT-INTEGRATION-V2.md` · `SECURITY-REVIEW.md` · `CI-SETUP.md` · `OIDC-CONFORMANCE.md` · `V2-UI-SYSTEM.md` · `V2-ERRORS.md`
## 7.5 一分钟体检

任何环境里跑这一条，就能判断服务是否正常（只需 curl + openssl）：

```bash
kubectl -n agent exec deploy/devbox -- sh /workspace/auth/v2/tools/healthcheck.sh
```

输出示例：

```
== endpoints ==
  ok    readyz 200
  ok    console 200
  ok    http redirects (301)

== tls ==
  note  notAfter=Feb 26 13:39:40 2027 GMT
  note  subject=CN = auth.dustlight.cn

== api probes ==
  ok    discovery 200
  ok    admin endpoint requires auth (401)

== cluster checks ==
  note  skipped: kubectl or a usable kubeconfig is not available here

HEALTH: ok
```

有 `kubectl` 与可用 kubeconfig 时（例如在运维机上 `export KUBECONFIG=...`），会额外检查 Pod 就绪、CronJob 计划与失败 Job。
脚本退出码即问题数量，可直接用于巡检任务。
## 7.6 容量与中断预算

| 项 | 现状 | 含义 |
| --- | --- | --- |
| HPA | server / web 各 2–6 副本，CPU 70% 触发 | 指标服务正常，`ScalingActive=True` |
| 节点余量 | node-3 CPU 请求 9%、内存请求 15% | 扩到 6 副本（每副本 100m/128Mi）仍有充足余量 |
| PDB | server / web 各 `minAvailable: 1` | 节点排空或滚动时最多同时停 1 个副本 |
| v1 | `api.dustlight.cn` 仍返回 200 | 切换前可随时回滚 |

注意 node-3 CPU limits 已超卖到 98%，属于集群既有状况；我们的服务是请求量小、限制宽松的一类，受影响有限，但节点整体负载高时仍可能被挤占。