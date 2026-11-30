# 当前状态（一页版）

> 更新时间：2026-11-30 18:00（UTC+8）。细节见 `V2-PARITY-FULL.md`（75 节）、`VERIFICATION.md`、`RUNBOOK.md`、`SECURITY-REVIEW.md`。

- 生产已切换：accounts.dustlight.cn 静态控制台（CDN+COS）、api.dustlight.cn 与 auth.dustlight.cn 均为 v2 API

## 1. 跑在哪

| 项 | 值 |
| --- | --- |
| 地址 | API：<https://api.dustlight.cn>；控制台：<https://accounts.dustlight.cn>（CDN + COS） |
| 命名空间 | `dustlight`，Helm release `auth-v2` |
| 副本 | server 2 / postgres 1 / redis 1（控制台静态部署；HPA 2–6） |
| 测试实例 | `auth-v2-test`、`auth-v2-captcha`（库 `auth_test`，集群内） |
| 证书 | Let's Encrypt，CN `auth.dustlight.cn`，到期 2027-02-26 |

## 2. 现在是什么状态

- `GET /readyz` → `{"status":"ready"}`（检查数据库与 Redis）
- 功能回归 **251 项全绿**（13 个套件，集群内 CronJob 实跑）
- 控制台页面冒烟：0 控制台异常、0 失败请求、桌面与 320/360/390 宽度均无横向溢出
- 数据：55 用户 / 109 组织 / 110 应用 / 152 成员，与 v1 字段级对齐（含 root 的密码与头像）
- 验证码：`captcha_mode=builtin`、`captcha_enabled=true`，登录/注册实测通过（一次性校验）
- 验证码：内置图形与 Google reCAPTCHA 可在【平台设置】切换，无需重启（私钥不下发）
- Redis / PostgreSQL 单实例重启均能自动恢复（实测 8–10 秒，不需重启应用）
- 滚动发布零中断（preStop + SIGQUIT，实测 150/150 成功）
- - 邮件：SMTP 已按 v1 凭据接通（smtp.exmail.qq.com:465），测试与找回密码邮件均已实发
一分钟体检：`v2/tools/healthcheck.sh`（端点 / TLS / discovery / 鉴权）
- 单元测试 13 项、`clippy` 零告警、`cargo fmt`、前端样式门禁通过

## 3. 定时任务（失败即告警）

| 任务 | 频率 | 失败含义 |
| --- | --- | --- |
| `auth-backup` | 每日 02:23 | 备份失败（本地 7 份 + AES-GCM 加密上传 COS） |
| `auth-cert-renew` | 每月 1 日 03:17 | 证书续期失败 |
| `auth-restore-drill` | 每月 3 日 04:13 | 备份不可恢复 |
| `auth-housekeeping` | 每周日 04:47 | 清理会话/授权/旧日志失败 |
| `auth-media-check` | 每周一 05:23 | 头像/图标引用的对象在存储里缺失 |
| `auth-sweep` | 每日 05:37 | 功能回归 |
| `auth-cert-check` | 每日 06:41 | 证书将在 14 天内过期 |

## 4. 需要你决策的事

1. 真实客户端 IP 透传 —— 现在 traefik 把上游地址写进 `x-forwarded-for`，按 IP 限流默认关闭。
2. 切换时间 —— 各应用把授权端点/issuer 指向新域名；30 个有回调的应用需要通知。
3. 真实短信/邮件凭据 —— 代码就绪，填 Secret 并开启即可。
4. v1 下线时间 —— 清单见 `V1-DECOMMISSION.md`。
5. 验证码形态 —— 保持图形验证码，还是切 Google reCAPTCHA（需要站点密钥）。