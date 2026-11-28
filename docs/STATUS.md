# 当前状态（一页版）

> 更新时间：2026-11-29 07:20（UTC+8）。细节见 `V2-PARITY-FULL.md`（31 节）、`RUNBOOK.md`、`SECURITY-REVIEW.md`。

## 1. 跑在哪

| 项 | 值 |
| --- | --- |
| 地址 | <https://auth.dustlight.cn>（ingress → traefik → 控制台 → API） |
| 命名空间 | `dustlight`，Helm release `auth-v2` |
| 副本 | server 2 / web 2 / postgres 1 / redis 1（HPA 2–6，仅 node-3） |
| 测试实例 | `auth-v2-test`、`auth-v2-captcha`（库 `auth_test`，集群内） |
| 证书 | Let's Encrypt，CN `auth.dustlight.cn`，到期 2027-02-26 |

## 2. 现在是什么状态

- `GET /readyz` → `{"status":"ready"}`（检查数据库与 Redis）
- 功能回归 **211 项全绿**（12 个套件，集群内 CronJob 实跑）
- 控制台 12 条路由冒烟：0 控制台异常、0 失败请求、无横向溢出（桌面 1440，移动 390/360/320）
- 数据：55 用户 / 109 组织 / 110 应用 / 152 成员，与 v1 字段级对齐
- 单元测试 13 项、`clippy` 零告警、`cargo fmt`、前端样式门禁通过

## 3. 定时任务（失败即告警）

| 任务 | 频率 | 失败含义 |
| --- | --- | --- |
| `auth-backup` | 每日 02:23 | 备份失败（本地 7 份 + AES-GCM 加密上传 COS） |
| `auth-cert-renew` | 每月 1 日 03:17 | 证书续期失败 |
| `auth-restore-drill` | 每月 3 日 04:13 | **备份不可恢复** |
| `auth-housekeeping` | 每周日 04:47 | 清理会话/授权/旧日志失败 |
| `auth-sweep` | 每日 05:37 | 功能回归 |
| `auth-cert-check` | 每日 06:41 | 证书将在 14 天内过期 |

## 4. 需要你决策的事

1. **root 密码仍是 `123456`** —— 启动日志每次都在告警，改密一条命令/一次点击的事。
2. **真实客户端 IP 透传** —— 现在 traefik 把上游地址写进 `x-forwarded-for`，导致按 IP 限流默认关闭（`AUTH_TRUSTED_PROXY=1` 可开）。要么改 traefik 的 `forwardedHeaders`，要么在入口 nginx 做 `limit_req`。
3. **切换时间** —— `CUTOVER-V2.md` 已写好步骤与回滚；需要决定何时把各应用的回调地址指向新域名、用户重新登录。
4. **真实短信/邮件凭据** —— 代码与模板已就绪（腾讯云短信 appId 1400370505、签名"光与尘"、模板 724575/1097914/1097917；SMTP），只差把生产密钥填进 Secret 并置 `AUTH_SMS_ENABLED=1`。
5. **v1 下线时间** —— `V1-DECOMMISSION.md` 列了要删的资源；建议在切换稳定一周后执行。

## 5. 常用命令

```bash
# 健康
curl -s https://auth.dustlight.cn/readyz

# 全量回归（集群内）
kubectl -n dustlight create job --from=cronjob/auth-sweep sweep-now
kubectl -n dustlight logs job/sweep-now

# 备份/恢复
kubectl -n dustlight create job --from=cronjob/auth-backup backup-now
kubectl -n dustlight apply -f v2/deploy/k8s/restore-drill-offsite.yaml

# 发布
bash v2/deploy/build-images.sh            # 集群内 kaniko 构建并导入
kubectl -n dustlight rollout restart deploy/auth-v2-auth-server deploy/auth-v2-auth-web
```

## 6. 代码位置

仓库 `/workspace/auth`，分支 `rust-rewrite`；离线包 `/workspace/auth-rust.bundle`。
`README.md` 顶部有 v2 的全部文档入口。