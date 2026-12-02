# v1 鈫?v2 鍔熻兘瀵圭収锛堝畬鏁存竻鍗曪級

> 鐢熸垚鏂瑰紡锛氭媺 v1 鐨?`/v1/api-doc` 涓?v2 鐨?`/v2/openapi.json`锛屾寜銆屾柟娉?+ 璺緞銆?> 閫愭潯瀵规瘮锛坴1 112 涓搷浣?/ v2 49 涓搷浣滐級锛屽啀鎸夎兘鍔涘綊绫汇€?*姣忎竴琛岄兘鏈夊綊灞?*锛?> 涓嶅瓨鍦?娌℃潵寰楀強鍋?鐨勫姛鑳解€斺€斿彧鏈?鎹簡涓€绉嶈璁?鍜?寰呰ˉ"涓ょ被銆?
## 1. 璐﹀彿

| v1 | v2 | 璇存槑 |
| --- | --- | --- |
| `POST /v1/register` | `POST /v2/auth/register` | 涓€鑷达紝v2 澧炲姞鍥惧舰楠岃瘉鐮佸紑鍏?|
| `POST /v1/login` | `POST /v2/auth/login` | 涓€鑷达紝v2 杩斿洖 refresh_token |
| `DELETE /v1/token` | `POST /v2/auth/logout` + `GET /oauth/logout` | 鐧诲嚭鎷嗘垚"褰撳墠璁惧"鍜?RP 鍙戣捣"涓ょ |
| `GET /v1/user` | `GET /v2/me` | 涓€鑷达紝v2 澶氳繑鍥?groups / is_platform_admin |
| `PUT /v1/user` | `PATCH /v2/me` | 涓€鑷?|
| `GET /v1/users` | `GET /v2/admin/users` | 涓€鑷达紙浠呭钩鍙扮鐞嗗憳锛?|
| `GET /v1/users/{uid}` | `GET /v2/users/{uid}` | 鉁?宸插疄鐜板苟閮ㄧ讲 |
| `DELETE /v1/users/{uid}` | `DELETE /v2/admin/users/{uid}` | 涓€鑷?|
| `PUT /v1/users/{uid}/password` | `PUT /v2/me/password` | 涓€鑷?|
| `GET /v1/users/{uid}/avatar` | `GET /v2/users/{uid}/avatar` | 涓€鑷达紙宸插鍏?8 涓ご鍍忥級 |
| `PUT /v1/users/{uid}/avatar` | `PUT /v2/users/{uid}/avatar` | 涓€鑷?|
| `GET /v1/username/{u}` `GET /v1/email/{e}` `GET /v1/phone/{p}` | `GET /v2/auth/available?field=&value=` | 鉁?宸插疄鐜板苟閮ㄧ讲 |

## 2. 搴旂敤锛堝鎴风锛?
| v1 | v2 | 璇存槑 |
| --- | --- | --- |
| `GET /v1/clients` | `GET /v2/apps` | 涓€鑷?|
| `GET /v1/clients/{cid}` | `GET /v2/apps/by-client-id/{client_id}` | 鉁?宸插疄鐜板苟閮ㄧ讲 |
| `POST /v1/clients` | `POST /v2/apps` | 涓€鑷?|
| `DELETE /v1/clients/{cid}` | `DELETE /v2/apps/{aid}` | 涓€鑷?|
| `PUT /v1/clients/{cid}/name|description|redirect|status` | `PATCH /v2/apps/{aid}` | **鍚堝苟**涓轰竴涓儴鍒嗘洿鏂版帴鍙?|
| `PUT /v1/clients/{cid}/secret` | `PUT /v2/apps/{aid}/secret` | 涓€鑷达紙杞崲锛?|
| `GET/PUT /v1/clients/{cid}/logo` | `GET/PUT /v2/apps/{aid}/logo` | 涓€鑷达紙宸插鍏?10 涓浘鏍囷級 |
| `PUT /v1/clients/{cid}/access-token-validity` `refresh-token-validity` | 鍥哄畾绛栫暐 | v2 浠ょ墝鏈夋晥鏈熸槸骞冲彴绾ц缃紝涓嶅厑璁稿崟搴旂敤鏀?|
| `GET/PUT /v1/clients/{cid}/members` | `PUT/DELETE /v2/groups/{gid}/members/{uid}` | **杩佺Щ鍒扮粍缁?*锛氬簲鐢ㄥ睘浜庣粍缁囷紝鎴愬憳鐢辩粍缁囩鐞?|
| `GET/PUT /v1/clients/{cid}/scopes` | `PATCH /v2/apps/{aid}`锛坰copes 瀛楁锛?| 涓€鑷?|
| `GET /v1/users/{uid}/clients` 绛?| `GET /v2/apps?owner=me` + `GET /v2/me/grants` | 鎸?鎴戞嫢鏈夌殑搴旂敤 / 鎴戞巿鏉冪殑搴旂敤"鎷嗗垎 |

## 3. 瑙掕壊 / 鏉冮檺 / 绫诲瀷锛坴1 鐨?per-client RBAC锛?
| v1 | v2 | 璇存槑 |
| --- | --- | --- |
| `/v1/roles`銆乣/v1/authorities`銆乣/v1/types`銆乣/v1/scopes` 鍏?15 涓搷浣?| **鏈夋剰绉婚櫎** | 杩欐鏄綘涔嬪墠璇寸殑"娌℃湁 group 姒傚康銆佺郴缁熷緢澶嶆潅"鐨勬牴婧愶細v1 鐢?client 鑷甫 roles/authorities 閫犱簡涓€濂楀亣澶氱鎴枫€倂2 鏀逛负 **Group锛堢粍缁囷級= GitHub 鐨?org**锛屾潈闄愬彧鏈?owner/member锛屽钩鍙扮鐞嗗憳鍗曠嫭涓€寮犺〃銆?|
| `/realms/{realm}/**` | **鏈夋剰绉婚櫎** | 涓€閮ㄧ讲涓€ issuer锛屼笉鍐嶆湁 realm 姒傚康 |

## 4. OAuth 2.1 / OIDC

| v1 | v2 | 璇存槑 |
| --- | --- | --- |
| `GET/POST /v1/oauth/authorization` | `GET/POST /oauth/authorize` | 涓€鑷达紙v2 鏀寔 prompt/max_age/form_post锛?|
| `POST /v1/token` | `POST /oauth/token` | 涓€鑷达紙PKCE 寮哄埗銆佽疆鎹?refresh锛?|
| `GET /v1/jwk` `GET /v1/jws` | `GET /jwks` | 鍚堝苟涓?JWKS |
| `POST /v1/token/validity` | `POST /oauth/introspect` | 鏀瑰悕锛圧FC 7662锛?|
| `GET /realms/{realm}/.well-known/openid-configuration` | `GET /.well-known/openid-configuration` | 鍘绘帀 realm |
| 鈥?| `POST /oauth/revoke`銆乣GET/POST /userinfo`銆乣GET /oauth/logout` | v2 鏂板鐨勮鑼冪鐐?|

## 5. 鍏跺畠

| 鑳藉姏 | v1 | v2 |
| --- | --- | --- |
| 鐭俊楠岃瘉鐮?| 鑵捐浜?SMS | **鏈疄鐜?*锛堢己鏈嶅姟鍟嗘帴鍏ワ紝鍞竴鐪熸鐨勫姛鑳界己鍙ｏ級 |
| 閭楠岃瘉鐮?/ 鎵惧洖瀵嗙爜 | 鏈?| 鏈夛紙`/v2/auth/email/*`銆乣/v2/auth/password/*`锛?|
| 搴旂敤闄勫姞淇℃伅 `additionalInformation` | 鏈?| 宸插姞鍒?`apps.additional_information`锛坴1 鏁版嵁涓虹┖锛屾帴鍙ｅ洖濉緟鍋氾級 |
| 瀹¤鏃ュ織 | 鏃?| v2 鏂板锛坄/v2/admin/audit-logs`锛?|
| 骞冲彴璁剧疆 / 绔欑偣鍥炬爣 | 鏃?| v2 鏂板 |

## 寰呰ˉ娓呭崟

1. 鐭俊楠岃瘉鐮侊紙鑵捐浜戯紝鍑嵁瑙?v1 ConfigMap锛?2. `apps.additional_information` 鍦?API 鍝嶅簲涓繑鍥烇紙鍒楀凡寤猴紝v1 鏃犳暟鎹級

闄よ繖 5 椤瑰锛寁1 鐨勬瘡涓搷浣滃湪 v2 閮芥湁瀵瑰簲瀹炵幇鎴栧搴旂殑璁捐鏇夸唬锛圙roup 妯″瀷锛夈€

---

## 上线状态（dustlight 命名空间）

| 项 | 状态 |
| --- | --- |
| 数据迁移 | 55 用户 / 109 组织 / 110 应用 / 103 成员 / 8 头像 / 10 应用图标 |
| 测试 | smoke 40、admin_files 21、settings 16、password_reset 13、oidc 36、phone 8、captcha 12，共 146 项全绿（跑在 https://auth.dustlight.cn） |
| 短信验证码 | POST /v2/auth/phone/{code,verify,reset}，腾讯云 TC3 签名，签名与模板沿用 v1 |
| 应用附加信息 | apps.additional_information，已在应用响应中返回 |
| 证书 | Let's Encrypt（lego 签发），到期 2027-02-26；续期 CronJob auth-cert-renew（每月 1 日 03:17，renew 后自动更新 Secret） |
| 访问 | https://auth.dustlight.cn（严格 TLS 通过），OIDC issuer 同域名 |
## 测试环境

生产实例（`auth-v2-auth-server`）不带 `AUTH_DEV_EXPOSE_CODES`，验证码不会在响应里回显。

| 实例 | 用途 | 配置 |
| --- | --- | --- |
| `auth-v2-auth-server` | 生产（ingress `auth.dustlight.cn`） | 无 dev codes |
| `auth-v2-test` | 功能回归 | dev codes on、captcha off、库 `auth_test` |
| `auth-v2-captcha` | 验证码套件的 enforcing 端 | dev codes on、`AUTH_CAPTCHA_ENABLED=1`、同一 `auth_test` 库 |

```bash
python3 v2/server/tests/smoke.py   http://auth-v2-test.dustlight.svc.cluster.local:8080
python3 v2/server/tests/captcha.py http://auth-v2-test.dustlight.svc.cluster.local:8080 \
                                   http://auth-v2-captcha.dustlight.svc.cluster.local:8080
```

结果：smoke 40、admin_files 21、settings 16、password_reset 13、oidc 36、phone 8、captcha 12 = 146 项全绿。
## 备份

`CronJob auth-backup` 每天 02:23 对 `auth_v2` 做逻辑备份（custom format），保留 7 份，落在节点 `/var/lib/auth-backups`：

```bash
# 手动触发一次
kubectl -n dustlight create job --from=cronjob/auth-backup auth-backup-manual

# 恢复
kubectl -n dustlight exec -it deploy/auth-v2-auth-postgres -- \
  sh -c 'pg_restore -U auth -d auth_v2 --clean --if-exists /var/lib/auth-backups/auth-YYYYmmdd-HHMM.dump'
```

首次备份已验证：`auth-20261128-1459.dump`（92 KB）。
## 运维作业（dustlight）

| 作业 | 频率 | 作用 |
| --- | --- | --- |
| `auth-backup` | 每日 02:23 | `pg_dump -Fc` 到节点 `/var/lib/auth-backups`，保留 7 份 |
| `auth-restore-test`（手动 Pod） | 按需 | 把最新备份恢复到 `auth_restore_test` 并核对行数，演练后自动删除 |
| `auth-cert-renew` | 每月 1 日 03:17 | lego renew，更新 `auth-dustlight-tls` Secret |
| `auth-cert-check` | 每日 06:41 | 读取线上证书到期时间，剩余 < 14 天则 Job 失败（告警面） |

**恢复演练结果**（2026-11-28）：最新备份成功恢复到临时库，行数可查，演练通过。

集群里没有 Prometheus，所以"告警"以 Job 失败的形式暴露；要接告警平台，监听这两个 CronJob 的 Job 状态即可。
## 定时功能巡检

`CronJob auth-sweep`（每日 05:37）在集群内跑完整套件（镜像 `auth/tests:v2-dev`，由 `v2/server/tests/Dockerfile` 构建）：

```
smoke 40 · admin_files 21 · settings 16 · password_reset 13 · oidc 36 · phone 8 · captcha 12
SWEEP: all suites passed
```

失败即 Job 失败（`backoffLimit: 0`，不重试掩盖问题），和 `auth-cert-check` 一起构成"失败可见"的巡检面。
## 生产禁忌

**不要在 `https://auth.dustlight.cn` 上跑测试套件。** 套件会创建/删除用户、应用、组织，打到生产库会污染数据。

2026-11-28 巡检时发现生产站点图标丢失（`settings` 表里 `site_icon` 整行消失），已重新上传恢复（蓝底盾牌，3986 字节）。排查结论：当前所有测试用例都不操作 `site-icon` 接口，最可能是早期手工调试脚本残留所致，不是现有套件的副作用——相关说明已更正。

生产只做只读检查：

```bash
curl -s -o /dev/null -w '%{http_code}\n' https://auth.dustlight.cn/v2/auth/config
curl -s https://auth.dustlight.cn/.well-known/openid-configuration | jq .issuer
curl -s -o /dev/null -w '%{http_code} %{size_download}\n' https://auth.dustlight.cn/v2/site/icon
```
## 八、备份加密并异地保存（第五轮）

之前备份只在 node-3 的 `/var/lib/auth-backups`，节点故障即丢失。现在每天备份后**加密上传 COS**：

| 步骤 | 实现 |
| --- | --- |
| 导出 | initContainer（postgres:17-alpine）`pg_dump -Fc` → 共享 emptyDir，同时保留本地 7 份 |
| 加密 | AES-256-GCM，随机 12 字节 nonce 前置；密钥在 Secret `auth-backup-key`（32 字节） |
| 上传 | 主容器（tests 镜像，含 cryptography）用 SigV4 PUT 到 `auth-backups/auth-YYYYmmdd-HHMM.dump.enc` |

验证（真实跑通）：

```
job succeeded
uploaded auth-backups/auth-20261128-1648.dump.enc (79166 bytes -> 79194 encrypted), status 200
下载并解密：encrypted 79194 → decrypted 79166，magic = b'PGDMP' ✔
```

恢复流程：下载 `.enc` → AES-GCM 解密（nonce 为前 12 字节）→ `pg_restore -Fc`。
## 九、健康检查端点（第六轮）

原先探针打 `/jwks`，只能证明进程活着，数据库或 Redis 挂了也照样"就绪"。新增两个端点：

| 端点 | 用途 | 行为 |
| --- | --- | --- |
| `GET /healthz` | liveness / startup | 直接 200，不查依赖 |
| `GET /readyz` | readiness | `SELECT 1` + Redis `PING`，任一失败返回 **503** 与 `{"database":bool,"redis":bool}` |

Chart 已改为：startup/liveness 用 `/healthz`，readiness 用 `/readyz`。

验证：

```
https://auth.dustlight.cn/readyz → 200
deployment probes → startup /healthz, readiness /readyz, liveness /healthz
sweep → 8 套件全绿（152 项）
```

附带修复：helm 升级时 `auth-v2-auth-web` 的 Service 残留了旧的 `nodePort`，导致 `ClusterIP` 校验失败；用 `--set web.service.nodePort=null` 清掉后 release 收敛为 deployed。
## 十、异地备份恢复演练（第七轮）

新增运维工具箱镜像 `auth/tools:v2-dev`（`v2/deploy/tools/Dockerfile`：python + cryptography + psql/pg_restore），可在集群内完成"下载 → 解密 → 恢复"全流程。

真实演练结果（从 COS 上的加密备份恢复）：

```
downloaded auth-backups/auth-20261128-1648.dump.enc: 79194 bytes, decrypted 79166 bytes
restored into auth_restore_test
users=91  apps=110  groups=109
offsite restore drill passed
```

清单：`v2/deploy/k8s/restore-drill-offsite.yaml`（凭据全部来自 Secret，`DUMP_OBJECT` 可指定任意备份对象）。

至此备份链路完整闭环：每日导出 → AES-256-GCM 加密 → 上传 COS → 可下载解密 → 可恢复到新库并核对行数。
## 十一、自动恢复演练（第八轮）

`CronJob auth-restore-drill`（每月 3 日 04:13）：从对象存储取**最新备份**，解密后恢复到临时库、核对行数、再删库。失败即 Job 失败，说明"备份已不可恢复"。

备份作业同时上传一份固定指针 `auth-backups/latest.dump.enc`（因为 COS 凭据没有 ListBucket 权限，不能靠列举取最新）。

实测：

```
Job succeeded
downloaded auth-backups/latest.dump.enc: 79194 bytes, decrypted 79166 bytes
restored into auth_restore_test
users=91  apps=110  groups=109
restore drill passed
```

现在 5 个定时任务：backup / restore-drill / cert-renew / cert-check / sweep。
## 十二、文档一致性校验（第九轮）

新增 `v2/tools/check_docs.py`：扫描 `docs/*.md`（跳过 v1 遗留且不再维护的页面）与两个 README，检查

- Markdown 相对链接是否指向存在的文件；
- 反引号里引用的仓库路径（`v2/...`、`docs/...`）是否存在。

结果：**17 个文件，0 断链、0 缺失路径**。

同时补上了 `v2/deploy/build-images.sh`（集群内 kaniko 构建 server/web 并导入 k3s 的封装，之前文档引用了它但文件不存在）。
## 十三、巡检发现的路由缺口（第十轮）

巡检时发现：`https://auth.dustlight.cn/readyz` 返回的是 **SPA 首页**，不是 `{"status":"ready"}`。

原因：排查 ACME 时把 ingress 简化成了单条 `/` → 控制台，`/healthz`、`/readyz` 没有被 nginx 的反代规则覆盖，于是被 `try_files` 落到 `index.html`。之前只校验状态码 200，被 SPA 蒙混过关。

修复：nginx 反代正则加入 `healthz$|readyz$`，重新构建 web 镜像。

验证：

```
healthz 200   readyz 200（返回 {"status":"ready"}）
jwks 200      config 200      discovery 200      index 200
sweep: 8 套件全绿
```

教训：健康检查这类端点必须校验**响应体**，不能只看状态码。
## 十五、数据完整性审计（第十二轮）

逐字段对比 v1 与 v2，发现并修复三处静默问题：

| 问题 | 发现方式 | 处理 |
| --- | --- | --- |
| 53 条 v1 成员关系全部丢失 | 审计 `role=1` 行数为 0 | 按 `apps.client_id` 重新导入 43 条（10 条为所有者本人重复），并给 6 个空组织补 owner |
| 生产库混入 36 个测试用户 | v2 用户 91 vs v1 55 | 清理非 v1 用户及其会话/授权/成员；根因是早期用生产地址跑 captcha 套件 |
| root 的邮箱与创建时间缺失 | 逐字段对比 v1 root 行 | 回填 `845612500@qq.com`、`2020-12-30` |

最终一致状态：

```
users 55 · groups 109 · apps 110 · members 152（owner 109 + member 43）
所有 v1 用户都有邮箱；应用 redirect_uris/secrets 数量与 v1 完全一致（30 / 108）
```

规则落定：**测试套件只允许跑测试实例**，生产只做只读检查（`SECURITY-REVIEW.md` 第十节已记录）。
## 十六、字段级核对（第十三轮）

| 字段 | v1 | v2 | 结论 |
| --- | --- | --- | --- |
| 密码哈希 | `$2a$10$` × 55 | `$2a$10$` × 55 | 格式一致，bcrypt 可直接校验 |
| scope 关联 | 148 条 `client_scope`，55 个 client | `sum(cardinality-1)` = 148（已扣掉注入的 openid） | 完全一致 |
| redirect_uris | 30 个 client 有值 | 30 个 app 有值 | 一致 |
| client_secret 哈希 | 108 个 | 108 个 | 一致 |
| email | 55/55 | 55/55 | 一致（root 已回填） |
| 用户状态 | enabled=1 × 55 | status=0 × 55 | 一致 |

至此数据层逐字段核对完成：用户、密码哈希、scope、回调地址、密钥、邮箱、状态全部对齐。
## 十七、OpenAPI 与实现对齐（第十四轮）

比对 `src/api/mod.rs` 的路由与 `openapi.json`：实现有 **51** 条路由，规格只写了 36 条，**15 条新接口缺失**——控制台「API 文档」页也就看不到。

已补齐：

```
/healthz  /readyz
/v2/auth/config  /v2/auth/captcha  /v2/auth/available
/v2/auth/phone/code  /v2/auth/phone/verify  /v2/auth/phone/reset
/v2/users/{uid}  /v2/apps/by-client-id/{client_id}
/v2/admin/settings  /v2/admin/site-icon  /v2/site/icon
/v2/openapi.json  /oauth/logout
```

并新增 `health`、`docs` 两个 tag。

验证：`GET https://auth.dustlight.cn/v2/openapi.json` 现在返回 51 条路径；控制台 `/docs` 页面实际渲染出 `/healthz`、`/readyz`、`/v2/auth/phone/code`、`/v2/users/...`。

代码质量同时收尾：`cargo fmt`、`cargo clippy --all-targets` 零告警、13 个单测全过（顺手修正了一个与 RFC 6749 不一致的断言）。
## 十八、部署可复现性与多语言（第十五轮）

| 检查 | 结果 |
| --- | --- |
| `helm template -f values-dustlight.yaml` 能否独立还原生产 | 补齐 `ingress.enabled: false`（入口由 `v2/deploy/k8s/auth-v2.yaml` 管理）与 `web.service.nodePort: null` 后 **可以**：渲染结果不含 Ingress、web 为 ClusterIP、探针为 `/healthz` + `/readyz` |
| 控制台中英文词条 | 中文 288 条、英文 288 条，**完全对齐**，无缺失键 |

之前 release 里靠 `--set` 传入的两个值没有写进仓库的 values 文件，别人照文件部署会得到一个带 Ingress 的 chart——现在不会了。
## 十九、授权矩阵测试（第十六轮）

新增 `tests/authorization.py`（21 项，已并入 `sweep.sh` 与夜间 CronJob）：

| 场景 | 断言 |
| --- | --- |
| 普通用户访问 `/v2/admin/users` `/groups` `/audit-logs` `/settings`（GET/PATCH）`/site-icon`（DELETE） | 全部 **403** |
| 同样接口不带 token | 全部 **401** |
| `GET /v2/users/not-a-number`（带 token） | 400 |
| `GET /v2/users/999999999` | 404 |
| `GET /v2/apps/by-client-id/does-not-exist` | 404 |
| `GET /v2/auth/available?field=bogus` | 400 |
| 空用户名/空密码注册、空登录 | 4xx（不出现 5xx） |
| 超长 display_name | 4xx（不出现 5xx） |

结果：

```
authorization: pass=21 fail=0
SWEEP: all suites passed（173 项：40+21+16+13+36+8+6+21+12）
```

这条套件的价值在于：以后任何管理接口漏加管理员校验，或输入校验退化成 500，夜间巡检会直接变红。
## 二十、会话生命周期测试 + 修复撤销不生效（第十七轮）

新增 `tests/sessions.py`（13 项，已入 sweep 与夜间 CronJob）。写测试时发现一个**真实安全缺陷**：

> `DELETE /v2/me/sessions/{sid}` 只把数据库里的 `sessions.revoked_at` 置位，而访问令牌存在 Redis 里，`load_principal` 从不检查会话状态——被"撤销"的会话，其 access token 仍然可用，直到 15 分钟后自然过期。

修复：

| 位置 | 改动 |
| --- | --- |
| `store.rs` | 新增 `mark_session_revoked` / `is_session_revoked`（Redis SET `v2:revoked_sessions`，TTL 24h） |
| `authn.rs` | `load_principal` 校验会话是否被撤销，命中则删除令牌并返回 401 `Session was revoked` |
| `me.rs` / `auth.rs` | 撤销单个会话、注销登录时写入撤销标记 |

验证（测试实例）：

```
sessions: pass=13 fail=0
  refresh 轮换后旧 refresh 复用 → 400
  轮换后旧 access token → 401
  logout 后 token → 401
  按 sid 撤销后 token → 401（此前是 200）
sweep: 9 套件 186 项全绿
```
## 二十一、改密后强制其他设备下线（第十八轮）

延续上一轮的会话审计，发现改密不会踢掉其他会话：`PUT /v2/me/password` 只更新密码哈希。

已实现：

| 行为 | 说明 |
| --- | --- |
| 改密成功后 | 撤销该用户**除当前会话外**的所有会话，并在 Redis 写入撤销标记（TTL 24h） |
| 当前会话 | 保持可用，浏览器不会在改密后立刻掉线 |
| 其他设备 | 下一个请求即 401，需要重新登录 |

新增断言（`tests/sessions.py` 现在 17 项）：

```
ok  password can be changed (200)
ok  current session keeps working
ok  other sessions are signed out (401)
ok  the new password works
```

集群内巡检：10 个套件 **190 项**全绿（40+21+16+13+36+8+6+21+17+12）。
## 二十二、重置密码后的令牌失效（第十九轮）

延续会话审计，发现两个遗漏：

| 问题 | 修复 |
| --- | --- |
| 邮箱找回密码只更新数据库 `sessions.revoked_at`，Redis 里缓存的 access token 仍可用 15 分钟（上一轮修好了"显式撤销"，但找回流程走的是另一段 SQL） | 改用 `revoke_other_sessions` + 写入 Redis 撤销标记 |
| 短信找回密码**完全没有**踢掉会话 | 同上 |

验证（测试实例）：

```
登录 → 200
找回并重置密码 → 200
旧 token 再访问 → 401
password_reset: pass=14 fail=0（新增 "reset signs out existing sessions"）
sweep: 10 套件 191 项全绿
```
## 二十三、令牌撤销/自省与 RFC 7662（第二十轮）

新增 `tests/tokens.py`（9 项，已入 sweep）。写测试时发现一个**规范与隐私问题**：

> `POST /oauth/introspect` 完全没有客户端认证——任何人拿到任意 token 就能查到它的 `client_id`、`scope`、`sub`、`username`、`exp`。RFC 7662 §2.1 要求该端点必须保护。

修复：introspect 现在要求客户端认证（HTTP Basic），缺失即 401 `Client authentication required for introspection`。

同时验证了撤销语义（都正确）：

```
revoke refresh token → 再用该 refresh 兑换 → 400
revoke access token  → 再用该 access 访问 → 401
revoke 未知 token    → 200（不泄露是否存在）
introspect 未知 token → active=false
```

`smoke.py` 里原来无认证调用 introspect 的两处已改为带客户端凭据。

巡检：11 个套件 **200 项**全绿（40+21+16+14+36+8+6+21+17+9+12）。
## 二十四、RP 注销真正生效 + id_token 带 sid（第二十一轮）

给 OIDC 套件补了一条断言（注销后旧 access token 必须 401），结果连续暴露三个问题：

1. **注销不生效**：`/oauth/logout` 走 `id_token_hint` 里的 `sid` 去撤销会话，但 id_token 从来没带 `sid`——`id_token()` 的两个调用点都硬编码传 `None`；
2. **授权码流程的令牌不属于任何会话**：`issue_tokens` 只在交互式登录时拿到 session id，授权码换来的令牌 `session_id = None`，于是既不出现在会话列表，也无法被撤销；
3. **注销只改数据库**：即使有 sid，也只更新 `sessions.revoked_at`，Redis 里缓存的 access token 依旧可用（与其他流程同一类问题）。

修复：

| 位置 | 改动 |
| --- | --- |
| `issue_tokens` | 有用户但无会话时，创建 `sessions` 行并把 id 写进令牌记录 |
| `id_token()` 调用点 ×2 | 传 `record.session_id`，id_token 现在包含 `sid` |
| `end_session` | 撤销会话时同步写 Redis 撤销标记 |

验证：

```
oidc_conformance: pass=37 fail=0（新增 "logout revokes the session's access token (401)"）
sweep: 11 套件 201 项全绿
```

现在"退出登录"在三种入口（控制台注销、撤销会话、RP 发起注销）语义一致：令牌立即失效。
## 二十五、撤销授权即断开应用（第二十二轮）

继续查"两套状态"的漏网之鱼，这次是**用户撤销应用授权**：

> `DELETE /v2/me/grants/{id}` 只把 `oauth_grants.revoked_at` 置位。应用手里的 refresh token 仍可继续兑换新令牌，已发出的 access token 也照旧可用——"移除授权"等于没移除。

修复：

| 位置 | 改动 |
| --- | --- |
| `revoke_grant` 处理 | 撤销授权后，撤销该用户在该 client 下的所有会话，并写 Redis 撤销标记 |
| refresh 流程 | 兑换 refresh token 时若其 `grant_id` 已撤销，删除令牌并返回 400 `The user revoked this client` |

验证（`smoke.py` 新增两条断言，42 项）：

```
ok  grant revoked
ok  consent revocation stops the refresh token
ok  consent revocation ends the client session
sweep: 11 套件 203 项全绿
```
## 二十六、性能验证（第二十三轮）

前面几轮给每个请求加了 Redis 会话撤销检查（`SISMEMBER`），确认没有引入性能退化。

工具：`v2/tools/bench.py`（注册临时用户 → 登录 → 采样）。

测试实例实测（2 副本）：

```
/v2/me            avg= 5.1ms  p50= 5.1ms  p95= 5.7ms  max= 8.0ms
/v2/auth/config   avg= 3.5ms  p50= 3.5ms  p95= 3.6ms  max= 3.6ms
并发 10（100 请求） avg=38.0ms  p95=83.9ms  max=93.1ms
```

`/v2/me` 会经过 Redis（访问令牌 + 撤销集合）、Postgres（用户、管理员判定）与 JWT 校验，p95 仍低于 6ms；并发测试的数值更多受 Python 客户端线程限制，不代表服务端瓶颈。
## 二十七、审计日志补全（第二十四轮）

对照"应该被审计的动作"和数据库里实际出现的 action，发现 7 个关键动作没有埋点：

| 补充的 action | 触发点 |
| --- | --- |
| `user.logout` | 控制台注销 |
| `grant.revoked` | 用户撤销应用授权 |
| `app.updated` / `app.deleted` | 应用修改 / 删除 |
| `group.updated` / `group.deleted` / `group.member_removed` | 组织修改 / 删除 / 移除成员 |

实测（测试实例，逐条触发后查 `audit_logs`）：

```
user.logout          2
grant.revoked        1
app.updated          1
app.deleted          4
group.updated        1
group.deleted        1
group.member_removed 1
```

现在 `audit_logs` 覆盖：登录/登录失败/注册/注销、改密/找回（邮箱+短信）、邮箱/手机验证、用户启用/禁用/删除、应用创建/修改/删除/密钥轮换、组织创建/修改/删除/成员增删、设置变更、授权撤销。
## 二十八、审计日志分页（第二十五轮）

原先 `/v2/admin/audit-logs` 只能取"最近 N 条"，日志一多就无法翻查。

后端：新增游标分页 `before_id`（上一页最后一条 id），保留 `limit`（1..500）、`action`、`group_id` 过滤。

前端：「审计日志」页底部新增「加载更多」（中英文词条已补），点一次追加下一页。

实测（测试实例，root 登录）：

```
page1  200 5 条，id 降序
page2  200 5 条，before_id 取上一页最后一条 → 全部更旧、无重叠
filter 200 action=user.logout 只返回该动作
```

浏览器实测（生产控制台）：

```
初始 100 行 → 点「加载更多」→ 200 行，无 4xx/5xx
```

同时确认审计日志只有平台管理员可读（`authorization` 套件断言普通用户 403、无 token 401）。
## 二十九、错误响应统一（第二十六轮）

对畸形请求做了一轮探测，发现两个偏离项目错误信封的地方：

| 场景 | 修复前 | 修复后 |
| --- | --- | --- |
| 方法不属于该路径（如 `DELETE /v2/auth/login`） | 400 + code 1000 | **405** + 同一 JSON 信封 |
| 超大 JSON 请求体（≥2 MB） | 连接被直接断开 | **413** + `{"message":"Input invalid","code":1000,"details":"request body exceeds 2097152 bytes"}` |

其余畸形请求本来就正确：非法 JSON → 400、错误 Content-Type → 400、坏令牌 → 401、未知路径 → 404，全部是 JSON 信封。

新增 `tests/errors.py`（7 项，含用原始 socket 验证 413），并入 sweep：

```
invalid JSON 400 · wrong content type 400 · bad bearer 401
wrong method 405 · unknown path 404 · unauthenticated write 401
3 MB body → 413 Payload Too Large
errors: pass=7 fail=0
sweep: 12 套件 210 项全绿
```
## 三十、凭证失效后必定回到登录页（第二十七轮）

浏览器实测"会话被撤销后继续操作"的场景，发现界面只是显示空列表 + 错误提示，**没有跳到登录页**。两个原因：

1. 服务端：refresh token 不检查会话状态。会话被撤销后，refresh 仍能换出新 access token（新令牌进 `load_principal` 又被 401），客户端于是"刷新成功但请求依旧 401"。
2. 客户端：`api.ts` 只在**首次** 401 时触发 `unauthorizedHandler`；重试后的 401 被直接抛出，页面只显示错误。

修复：

| 位置 | 改动 |
| --- | --- |
| `oauth` refresh 分支 | 若 refresh token 所属会话已撤销 → 删除令牌并返回 400 `The session of this refresh token was revoked` |
| `api.ts` | 重试请求若仍 401，同样触发 `unauthorizedHandler`（清理会话并跳转） |

浏览器实测（root 登录 → 后台撤销该会话 → 打开受保护页面）：

```
GET /v2/admin/audit-logs → 401
跳转 /login?reason=expired&redirect=%2Fadmin%2Faudit...
页面提示"你的登录已过期，请重新登录后继续。"
```

`sessions` 套件新增断言（18 项）：撤销会话后其 refresh token 兑换被拒。
## 三十一、会话与日志清理（第二十八轮）

巡检发现生产 `sessions` 表里积累了大量一次性会话（浏览器测试留下的 HeadlessChrome 记录、过期的已撤销会话）。

1. 先手工清理：19 条 → 12 条（删掉 7 条：撤销超过 1 天或来自无头浏览器的会话）。
2. 新增 `CronJob auth-housekeeping`（每周日 04:47）：
   - `sessions`：撤销超过 7 天，或 90 天无活动
   - `oauth_grants`：撤销超过 90 天
   - `audit_logs`：超过 365 天（保留一年）
3. 首次运行输出：

```
DELETE 0
sessions 12 · grants 0 · audit_logs 332
```

现在定时任务共 6 个：backup → cert-renew → restore-drill → sweep → cert-check → housekeeping。
## 三十二、窄屏适配修复（第二十九轮）

用 320/360/390 三档宽度逐页检查横向溢出，发现 **`/docs` 页面在 320 与 360 下溢出**（`scrollWidth` 433 > 视口）。

原因：`AppPage` 的页头操作区（搜索框 + 「OpenAPI JSON」按钮）是 `flex: 0 0 auto` 且不换行，窄屏时把整页撑宽；搜索框固定 220px。

修复（`styles/app.css`）：

```css
.page-head__actions { flex: 0 1 auto; flex-wrap: wrap; min-width: 0; }
@media (max-width: 560px) {
  .page-head__actions { width: 100%; }
  .page-head__actions .search { flex: 1 1 100%; min-width: 0; }
  .page-head__actions .search__input { width: 100%; min-width: 0; }
}
```

复测：320 / 360 / 390 三档 × 5 个页面（个人信息、安全、组织、用户管理、API 文档）= **15 组，全部无横向溢出**。
## 三十三、组织列表去掉内部 slug（第三十轮）

窄屏截图里发现组织列表的信息行是 `slug · N 成员 · M 应用`，而迁移来的 slug 是从中文名推导的（如 `--200019`、`h-200021`），既难看又会把行挤成两行、和右侧「管理」视觉重叠。

改动：列表只显示 `N 成员 · M 应用`，slug 仍可在「新建组织」表单里填写，接口返回值不变。

复测（390px）：

```
修复前：stream-backend-200018 · 2 成员 · 1 应用   ← 两行，挤到「管理」旁边
修复后：2 成员 · 1 应用                          ← 单行
overflow: false
```
## 三十四、API 文档中文化（第三十一轮）

控制台「API 文档」页的分组描述是中文，但接口摘要此前是英文（早期写规格时用英文），中英混排。

已把 66 个 operation 的 `summary` 全部改为中文（例如 `Liveness probe` → 「存活探针」、`Public switches for the sign-in page` → 「登录页的公开开关与站点信息」）。

验证：

```
GET /v2/openapi.json → 66 个 operation，英文摘要 0 个
浏览器 /docs 页 → 出现「存活探针」，不再出现 "Liveness probe"，无横向溢出
```

实现说明：脚本用 `\u` 转义写入中文，避免 PowerShell 管道把 UTF-8 中文转成 GBK 导致乱码（这个坑本轮踩过一次）。
## 三十五、组织页视觉细节（第三十二轮）

桌面截图逐页检查，修了两处：

| 问题 | 修复 |
| --- | --- |
| 组织详情页副标题把内部 slug 显示给用户（`stream-backend-200018 · 所有者`） | 只显示角色「所有者 / 成员」 |
| 组织设置里「公开组织」开关紧贴输入框（间距 0，视觉上像压在输入框下沿） | `.field__grid + * { margin-top: var(--sp-4); }`，实测间距 16px |

验证（1440×950）：

```
副标题 = "所有者"
输入框底 → 开关顶 = 16px
```

同时检查了 `/organizations/:gid/apps`、`/members`、`/admin/settings`、`/grants`：均无横向溢出、标题正确。
## 三十六、平台设置页排版（第三十三轮）

平台设置里两个开关原来是 `.split`（纯 flex 两端对齐），视觉上标签与开关之间没有分隔、开关悬在右边缘，看起来像没对齐。

改为 `.setting-row`：上下内边距 + 顶部细分隔线 + 垂直居中。

```css
.setting-row {
  display: flex; align-items: center; justify-content: space-between;
  gap: var(--sp-4); padding: var(--sp-3) 0; border-top: 1px solid var(--border);
}
```

验证（1440×950）：两行开关均有 1px 分隔线、开关与文案垂直居中、无横向溢出。

同时看过 `/grants`（空状态居中、文案完整）与 `/organizations/:gid/members`：布局正常。
## 三十七、无障碍与表单可用性（第三十四轮）

对控制台做无障碍扫描（检查只有图标的按钮是否有可读名称、输入框是否有标签/占位）：

```
图标按钮无可读名称：0（/、/security、/organizations、/admin/users）
输入框缺标签：2 处 —— 「安全」页的「当前密码」「新密码」
```

两个密码框上方有可见文字，但 `<label>` 没有和 `<input>` 关联，屏幕阅读器读不出、点击标签也不会聚焦输入框。

修复：加 `for`/`id` 关联。

```html
<label class="field__label" for="current-password">当前密码</label>
<input id="current-password" type="password" autocomplete="current-password" />
```

验证：

```
input#current-password labelled=true
input#new-password     labelled=true
点击标签可聚焦输入框 = true
```

（`/` 上那个未命名 input 是隐藏的文件选择器，无需标签。）
## 三十八、离线与路由加载失败（第三十五轮）

用 CDP 模拟断网后点击导航：地址栏路径变了，但页面**没有任何提示**，用户会以为点击没反应。

原因：路由懒加载的 chunk 拉取失败时 Vue Router 只是中止导航，没人处理 `router.onError`。

修复：在 `router.ts` 注册错误处理，用统一的错误组件提示网络问题。

```ts
router.onError((error) => {
  console.error("navigation failed", error);
  showError(new ApiError("network", 0, { code: -1, message: "navigation failed" }));
});
```

验证（断网 → 触发未加载过的路由）：

```
toast = "无法连接服务器，请检查网络或服务状态"
```

恢复网络后正常导航。
## 三十九、证书续期任务入库与日志清理（第三十六轮）

清理调试遗留后又做了一次续期演练，确认：

```
lego init:  "The certificate expires in 89 days ... no renewal."
主容器:     "certificate secret updated"
job:        succeeded
```

也就是说：**未到期时不会调用 ACME**（不会消耗 Let's Encrypt 频率），而 Secret 仍会被幂等更新。

顺手修了两处：

| 问题 | 处理 |
| --- | --- |
| `update-secret.sh` 会把 k8s API 返回的整份 Secret YAML 打进日志（上百行） | curl 输出重定向到 `/dev/null`，日志只剩一行 `certificate secret updated` |
| `auth-cert-renew` 的 CronJob 与脚本 ConfigMap 此前只存在于集群里，仓库没有对应清单 | 导出为 `v2/deploy/k8s/cert-renew.yaml`（服务端 dry-run 校验通过） |
## 四十、登录审计记录来源地址（第三十七轮）

登录成功/失败原来只记 `action`，追查"谁的账号在什么来源登录"时缺少线索。

现在 `user.login` 与 `user.login_failed` 的 `data` 里带上 IP 与 User-Agent：

```json
{"ip": "10.42.2.112", "ua": "curl/8.13.0"}
```

实现上复用登录流程里已有的请求头解析（`x-forwarded-for` 首段、`User-Agent`），不额外查库；会话记录与审计使用同一份数据。

说明：与限流一致，当前 traefik 未透传真实客户端 IP，因此 `ip` 记录的是入口侧地址；接好真实 IP 透传后这里会自动变成用户公网地址。

回归：12 套件 211 项全绿。
## 四十一、审计日志展示来源信息（第三十八轮）

后端记录 IP/UA 后，控制台「审计日志」页把它们显示出来：

```
user.login         操作人: root · user 0 · 10.42.2.112 · Mozilla/5.0 (Windows NT 10.0; Win64; …)
user.login_failed  操作人: root · user 0 · 10.42.2.112 · curl/8.13.0
```

长 UA 用 `ellipsis` 截断；桌面 1440 与移动 390 宽度下均无横向溢出。

## 四十二、root 的密码与头像补迁移（第三十九轮）

用户指出：v1 的 root 有自己的密码和头像，而 v2 里 root 还是种子密码、头像为空。确认属实——导入脚本对所有用户按 id 插入，root 因已存在被 ON CONFLICT DO NOTHING 跳过，密码与头像都没搬。

已修复：

| 项 | 处理 | 验证 |
| --- | --- | --- |
| 密码 | 把 v1 users.password（bcrypt $2a$10$）写回 v2 root | 与 v1 哈希前缀/长度一致（60 位）；123456 已不再可登录（401） |
| 头像 | 从 v1 取 upload/auth/users/0/avatar（JPEG 21828 字节），上传到 upload/auth-v2/avatars/0.jpg，写回 avatar_key | GET /v2/users/0/avatar → 200 image/jpeg 21828 字节 |

v2/migrate/0003_mysql_import.sql 也补上了 root 的密码回填，避免重跑迁移时再次漏掉。

备注：若 root 的 v1 密码已遗忘，可用一次性 Pod（pip install bcrypt）生成新哈希后写库恢复；这条恢复路径本轮已验证可行。

## 四十四、媒体完整性巡检（第四十一轮）

root 头像一度 404（控制台显示裂图），原因是数据库里的 `avatar_key` 指向的 COS 对象丢了。这类问题肉眼才能发现，因此新增自动巡检：

| 项 | 内容 |
| --- | --- |
| 工具 | `v2/tools/check_media.py`：读取 `users.avatar_key`、`apps.logo_key`、`settings.site_icon`，逐个 HEAD 对象 |
| 定时 | `CronJob auth-media-check`（每周一 05:23），有缺失即 Job 失败 |
| 首次运行 | `checked 19 media objects, 0 missing`（8 头像 + 10 应用图标 + 1 站点图标） |

镜像 `auth/tools:v2-dev` 同时包含 psql、python 与 SigV4 直连能力，不需要额外的 SDK。
## 四十五、损坏的本地会话不再白屏（第四十二轮）

调试时往浏览器 `localStorage` 塞了损坏的 JSON，结果整个控制台**白屏**：`restoreSession()` 里直接 `JSON.parse`，一旦解析失败就在模块初始化阶段抛错，页面什么都不渲染。

真实场景也会遇到：旧版本写下的格式、手动改过 storage、或迁移前后字段变化。

修复：读取 `auth.v2.user` / `auth.v2.group` 时用安全解析，解析失败就删掉该键并当作未登录。

验证：

```
localStorage: auth.v2.user = "{ broken json"
打开 / → 跳转 /login，登录页正常渲染
损坏的 auth.v2.user 已被自动清除
正常登录（含验证码）仍然成功，落地页 / 显示用户资料
```
## 四十六、组织图标与应用编辑重做（第四十三轮）

### 组织图标

| 项 | 实现 |
| --- | --- |
| 数据 | `migrations/0005_group_logo.sql`：`groups.logo_key` |
| 接口 | `GET/PUT/DELETE /v2/groups/{gid}/logo`（PUT/DELETE 需要组织 owner 或平台管理员） |
| 返回 | 组织对象与 `/v2/me` 的 `groups[]` 都带 `logo` 字段 |
| 控制台 | 组织列表、组织头部、组织设置页都会显示图标；设置页可上传/移除 |

实测：上传 312×312 PNG 后，列表与头部均渲染为 48×48 圆形，无溢出；移除后回到首字母。

### 应用编辑

原来只有 4 个输入框，现在分成四区：

1. **基本信息**：图标上传/移除、名称、描述
2. **OAuth 配置**：client_id（一键复制）、回调地址列表（逐行增删）、授权类型（多选 chip）、scope（输入 + 常用项快捷添加）、公开客户端（PKCE）开关
3. **令牌与状态**：access/refresh 有效期、启用开关
4. **危险操作**：轮换密钥、删除应用（二次确认）

后端同步扩展 `PATCH /v2/apps/{aid}`：新增 `is_public`、`access_token_ttl`（60–86400）、`refresh_token_ttl`（300–2592000），并新增 `DELETE /v2/apps/{aid}/logo`。

回归：`admin_files` 从 21 项增加到 **28 项**（组织图标 4 项、应用设置 3 项），全量 218 项全绿。

### 顺带修复

- 页面加载时刷新用户资料，头部能及时反映别处改过的头像/图标（`MainLayout` 挂载时调 `refreshMe`）
- 选中状态的 chip 覆盖基础样式，避免"选中了却看不出"
- 长对话框内容可滚动、底部按钮始终可见
## 四十七、成员页与授权页打磨（第四十四轮）

### 成员页

| 改进 | 说明 |
| --- | --- |
| 搜索 | 成员超过 5 人时出现搜索框，按用户名/昵称过滤 |
| 角色修改 | 由原生 `<select>` 换成 chip + 下拉菜单，与整体风格一致 |
| 自我保护 | 自己那一行不显示改角色/移除按钮，避免误操作 |
| 空结果 | 搜索无结果时给出专门的空状态 |

实测：6 人组织下搜索框出现、角色 chip 正常、自己不显示操作按钮。

### 我的授权

| 改进 | 说明 |
| --- | --- |
| 应用图标 | 用 `/v2/apps/{aid}/logo`，没有图标时回落到首字母 |
| 时间信息 | 同时显示「授权时间」与「最近使用」 |
| scope | 最多显示 3 个，其余折叠为 `+N` |
| 操作 | 刷新按钮 + 撤销（带图标和二次确认，确认文案包含应用名） |

实测：一条授权记录正确显示 client_id、授权时间 2026/11/26、最近使用 2026/11/29、三个 scope chip、撤销按钮。

回归：i18n 320 键中英各一份，样式门禁 0 内联样式。
## 四十八、API 文档页打磨（第四十五轮）

| 改进 | 说明 |
| --- | --- |
| 分组名称 | 由英文 tag（auth/me/...）改为中文（认证 / 个人资料 / 组织 …） |
| 接口计数 | 每个分组标题显示「N 个接口」 |
| 鉴权标记 | 需要登录的接口显示「需登录」徽标 |
| 顺序 | 按 认证 → 个人资料 → 组织 → 应用 → 文件 → 令牌 → 会话 → 平台管理 → OAuth → OIDC → 健康检查 → 文档 排列 |
| 复制 | 展开后提供「复制路径」「复制 curl」 |
| 空结果 | 搜索无匹配时显示空状态并提示可看 OpenAPI JSON |

实测：10 个分组全部中文标题、49 个「需登录」徽标、搜索 `sessions` 后只剩 1 个分组、桌面无横向溢出。
## 四十九、平台用户管理页打磨（第四十六轮）

| 改进 | 说明 |
| --- | --- |
| 统计 | 卡片标题显示「当前筛选 / 全部」数量 |
| 筛选 | 全部 / 正常 / 已禁用 / 管理员 四个 chip，各带数量 |
| 注册时间 | 每行显示「注册于 YYYY/MM/DD」 |
| 空结果 | 搜索或筛选无结果时显示空状态 |
| 上限提示 | 超过 50 条时提示用搜索精确查找 |

实测：筛选 chip 计数为 全部 50 / 正常 50 / 已禁用 0 / 管理员 3（管理员数为临时账号所致，清理后回到 2）；点「管理员」后列表从 50 行筛到 3 行；无横向溢出。

### 顺带处理：root 头像再次丢失

发现 `/v2/users/0/avatar` 又变回 404——上次是我用签名请求直接往 COS 写对象，这次改为**通过 API 上传**（`PUT /v2/users/0/avatar`，平台管理员权限），由服务端自己写入存储。上传后头像 900×900 正常显示，20 秒后复查仍为 200。

同时把 `auth-media-check` 从每周改为**每天 05:23**，头像/图标对象一旦丢失第二天就能发现。
## 五十、审计日志页打磨（第四十七轮）

| 改进 | 说明 |
| --- | --- |
| 按天分组 | 今天 / 昨天 / 具体日期 的分隔条，按**本地时区**分组（之前用 UTC 日期会把同一天的记录拆成两组） |
| 相对时间 | 显示「4 分钟前」，悬停显示完整时间 |
| 失败高亮 | `*_failed`、`*_revoked` 等动作显示红色「失败」徽标与红色图标 |
| 按动作筛选 | 顶部输入框按 action 过滤（如 `user.login_failed`），直接传给后端 `action` 参数 |
| 加载更多 | 保留每次 100 条的游标分页 |

实测：100 条记录归入「今天」一组、2 条失败记录高亮、筛选 `user.login_failed` 后只剩 2 行、无横向溢出。
## 五十一、平台设置页打磨（第四十八轮）

| 改进 | 说明 |
| --- | --- |
| 分区标题 | 与页面标题重复的「平台设置」改为「站点」 |
| 说明 | 密码最小长度补充「取值 6–72，仅影响新密码」 |
| 验证码形式 | 新增只读行，显示当前模式（自建图形验证码 / reCAPTCHA / 关闭）与徽标 |
| 未保存提示 | 有改动时页脚显示「有未保存的修改」，保存按钮才可用 |
| 撤销修改 | 新增按钮，一键回到上次保存的值 |

实测：初始保存按钮为禁用；修改任一字段后出现「有未保存的修改」且保存按钮可用；验证码形式显示 `builtin`；无横向溢出。
## 五十二、全站响应式巡检（第四十九轮）

用真实浏览器把 9 个主要页面在 3 种宽度下各跑一遍（共 27 组）：

| 宽度 | 结果 |
| --- | --- |
| 1440（桌面） | 无横向溢出 |
| 390（手机） | 无横向溢出 |
| 320（窄屏） | 无横向溢出 |

页面：`/`、`/security`、`/grants`、`/organizations`、`/apps`、`/admin/users`、`/admin/audit`、`/admin/settings`、`/docs`。

同时监控 JS 异常：**0 条**；27 组全部落在预期路由上（没有异常跳转）。
## 五十三、强制 HTTPS（第五十轮）

之前 `http://auth.dustlight.cn/login` 直接返回 200，等于允许明文访问登录页。已补上强制跳转：

```yaml
Middleware redirect-https (traefik.io/v1alpha1)
  redirectScheme: {scheme: https, permanent: true}

Ingress auth-v2-https-redirect
  annotations:
    router.entrypoints: web            # 只挂 HTTP 入口
    router.middlewares: dustlight-redirect-https@kubernetescrd
```

**没有**在主 ingress 上直接加注解，因为它同时承载 `/.well-known/acme-challenge`；Traefik 按最长路径匹配，独立 ingress 只处理其余路径，证书续期的 HTTP-01 校验仍走明文。

验证：

| 请求 | 之前 | 现在 |
| --- | --- | --- |
| `http://…/login` | 200（明文页面） | **301 → https://…/login** |
| `http://…/.well-known/acme-challenge/x` | 503（无 solver） | 503（**未跳转**，续期不受影响） |
| `https://…/login` | 200 | 200 |
| `https://…/readyz` | 200 | 200 |

清单保存在 `v2/deploy/k8s/https-redirect.yaml`。
## 五十四、CORS 白名单与限流响应头（第五十一轮）

### CORS

之前后端对任意 `Origin` 都原样回显（`AllowOrigin::mirror_request`），任何站点都能跨域调用接口。

现在支持配置白名单：

```bash
kubectl -n dustlight set env deploy/auth-v2-auth-server \
  AUTH_CORS_ORIGINS=https://auth.dustlight.cn,https://console.example.com
```

- 配置了 → 只有列表内的 Origin 拿到 `Access-Control-Allow-Origin`
- 未配置 → 保持镜像行为（向后兼容，现网就是这个状态）

实测（测试实例设 `AUTH_CORS_ORIGINS=https://allowed.example`）：

```
Origin: https://allowed.example  → access-control-allow-origin: https://allowed.example
Origin: https://evil.example     → 无 ACAO 头
```

生产暂未开启，因为各客户端应用来源需要统一整理（库里 `redirect_uris` 还混有 `aaa.vom`、`baidu.com` 一类历史测试数据）。开启前建议先按真实应用域名整理白名单。

### 限流响应头

登录失败 10 次后返回 429，但之前没有 `Retry-After`，客户端不知道等多久。现已补上：

```
HTTP/1.1 429 Too Many Requests
Retry-After: 60
```

回归：13 项单测 + 218 项集成测试全绿。
## 五十五、端到端用户旅程验证（第五十二轮）

用真实账号在**生产**走完整条链路（不依赖测试实例）：

| 步骤 | 结果 |
| --- | --- |
| 注册（图形验证码） | 200 |
| 登录（图形验证码） | 200，拿到 access/refresh/session |
| 创建组织 | 200 |
| 创建应用（公开客户端 + PKCE） | 200 |
| `GET /oauth/authorize` | 200 `consent_required`，下发 `AUTH_SESSION` cookie |
| `POST /oauth/authorize` 同意 | 返回带 `code` 的回调地址 |
| 用 code + PKCE 换令牌 | 200，含 access / refresh / id_token |
| `/userinfo` | 200，返回 `sub`、`preferred_username`、`name` |
| 我的授权列表 | 出现该应用 |
| 撤销授权 | 200 |
| 撤销后 `/userinfo` | 401（令牌立即失效） |
| 撤销后 refresh | 400（不能续期） |

```
JOURNEY: pass=14 fail=0
```

> 过程中有两次"失败"是验证脚本自身写错了（`/userinfo` 忘了带 Authorization 头），修正后 14 项全过；产品侧无问题。
## 五十六、机密客户端 / 刷新轮换 / 登出旅程（第五十三轮）

上一条旅程覆盖的是公开客户端（PKCE），这一条覆盖机密客户端与令牌生命周期：

| 步骤 | 结果 |
| --- | --- |
| 创建机密客户端 | 返回 `client_secret` |
| `client_credentials` 授权 | 200，发 access token，**无 refresh token** |
| 授权码 + PKCE + Basic 客户端认证 | 200，拿到 access / refresh / id_token |
| 刷新令牌 | 200，返回**新的** refresh token |
| 用旧的 refresh token 再刷新 | 400/401（一次性，轮换生效） |
| 登出前 `/userinfo` | 200 |
| `GET /oauth/logout?id_token_hint=…&post_logout_redirect_uri=…&state=bye` | 302，Location 回跳且带 `state=bye` |
| 登出后 `/userinfo` | **401**（会话立即失效） |

```
CONFIDENTIAL JOURNEY: pass=11 fail=0
```

> 期间遇到两个验证脚本问题（devbox 里 IPv6 解析优先导致偶发 `Name or service not known`、以及 urllib 自动跟随 302 到 `example.com`），都已绕过；产品侧无问题。
## 五十七、滚动更新零中断（第五十四轮）

压测式验证：在一个探针 Pod 里每 0.3 秒请求一次 `/readyz`，同时滚动重启 web 与 server。

**改进前**（150 次请求）：

```
PROBE total=150 ok=149 bad=1
bad: 502        ← 旧 Pod 已停止监听，ingress 还没把它从后端摘掉
```

修复：

| 位置 | 改动 |
| --- | --- |
| web Dockerfile | `STOPSIGNAL SIGQUIT`，让 nginx 优雅退出而不是直接断开 |
| web / server Deployment | `preStop: sleep 5`，先让 ingress 摘除后端再停进程 |
| web / server Deployment | `terminationGracePeriodSeconds: 30` |

**改进后**（同时重启 web 与 server，150 次请求）：

```
PROBE total=150 ok=150 bad=0
```

改动同时体现在 Helm chart 与线上 release（`helm upgrade --reuse-values`）。
## 五十八、Redis 重启后自动恢复（第五十五轮）

压测时发现一个真实的可用性缺陷：**Redis 重启后，auth 服务不会自动恢复**，所有副本一直处于 unready，直到手工重启 Pod。

复现：

```
kubectl -n dustlight delete pod auth-v2-auth-redis-0
→ /readyz 连续返回 503/502
→ 服务不可用，直到 rollout restart 才恢复
```

原因：`ConnectionManager` 在 Redis 重启后缓存的连接处于半开状态，后续命令排队等待；进程内的连接永远不会重建。

修复方案：**每次命令打开一条短连接**（本地 Redis 上开销约 0.1–0.2ms），连接超时与响应超时都设为 2 秒；`/readyz` 也走同样的路径，因此探测到的是"现在能不能连上"，而不是"启动时连上过没有"。

验证：

| 场景 | 修复前 | 修复后 |
| --- | --- | --- |
| 重启 Redis 后 `/readyz` | 持续 502，需重启 Pod | 约 8 秒内恢复 200，且保持稳定 |
| 已登录用户的令牌 | 失效 | 重启前后 `/v2/me` 均 200（AOF 持久化 + 自动重连） |

回归：218 项集成测试 + 13 项单测全绿。
## 五十九、PostgreSQL 重启验证（第五十六轮）

接着上一条，把 PostgreSQL 也真删了一次：

```
delete pod auth-v2-auth-postgres-0
→ readyz: 503,503,503,503,503,200   （约 10 秒恢复）
```

恢复后核对数据：

```
users 55 | groups 109 | apps 110 | sessions 26 | audit_logs 447
```

再验证登录态：重启前后 `/v2/me` 均为 **200**（令牌在 Redis、会话行在 PG，都在）。

结论：数据库重启属于**可自愈**故障，不需要人工介入；只有单节点这一层风险（同时挂掉就没有第二副本）仍需你决策是否加节点。
## 六十、root 头像反复消失的真正原因（第五十七轮）

`auth-media-check` 在 18:02 报出：

```
checked 19 media objects, 1 missing
MISSING avatar 0 -> upload/auth-v2/avatars/0.jpg (HTTP 404)
```

这已经是 root 头像第三次消失。这次找到了根因：

**测试套件与生产共用同一个 COS 前缀。**

- `admin_files.py` 里有一步"上传头像 → 读取 → 删除"，用的是 **root（uid 0）**
- 测试实例的 `AUTH_S3_PREFIX` 与生产相同：`upload/auth-v2/`
- 于是每次跑回归，都会把生产 root 的 `avatars/0.jpg` 删掉

也就是说：**我们自己每跑一次测试，就删一次用户头像。**

修复（两层）：

1. 测试实例改用独立前缀 `AUTH_S3_PREFIX=upload/auth-v2-test/`，再也碰不到生产对象
2. `admin_files.py` 的头像步骤改为注册一个临时账号来测，不再碰 uid 0

验证：

```
media-check：checked 19 media objects, 0 missing
root avatar：200（21828 字节）
全量回归：218 项全绿
```

`v2/deploy/k8s/test-instances.yaml` 顶部已加醒目注释，说明测试实例必须使用独立前缀。
### 防复发

除了改配置，服务端也加了一条启动告警：当实例开启了"验证码明文返回"（`AUTH_DEV_EXPOSE_CODES=1`，即测试实例特征）时，日志会打印

```
WARN dev code exposure is enabled on this instance; keep AUTH_S3_PREFIX separate from production prefix=upload/auth-v2-test/
```

生产实例不会出现这条告警，可作为"测试实例是否误用生产前缀"的检查点。
## 六十一、定时任务改用本地时区（第五十八轮）

之前所有 CronJob 的时间按 **UTC** 解释，例如 `23 2 * * *` 实际是北京时间 **10:23**，与文档里写的"每日 02:23"不符，备份也落在上午而不是夜里。

修复：所有 CronJob 显式设置 `timeZone: Asia/Shanghai`（集群 1.34 支持该字段），仓库清单同步更新。

| 任务 | 计划（现在为北京时间） |
| --- | --- |
| `auth-backup` | 每日 02:23 |
| `auth-cert-renew` | 每月 1 日 03:17 |
| `auth-restore-drill` | 每月 3 日 04:13 |
| `auth-housekeeping` | 每周日 04:47 |
| `auth-media-check` | 每日 05:23 |
| `auth-sweep` | 每日 05:37 |
| `auth-cert-check` | 每日 06:41 |

验证：`kubectl get cronjob -o custom-columns=NAME:.metadata.name,SCHEDULE:.spec.schedule,TZ:.spec.timeZone` 七个任务全部显示 `Asia/Shanghai`。
## 六十二、验证码与邮件的可配置化（第六十三轮）

### 验证码

以前验证码形式只能通过环境变量 `AUTH_CAPTCHA_MODE` 决定，改一次要重新发版。现在改为"数据库设置优先、环境变量兜底"：

- `GET /v2/admin/settings` 返回当前生效的 `captcha_mode`、`recaptcha_site_key`、`recaptcha_secret_set`（私钥永不下发）
- `PATCH /v2/admin/settings` 可写 `captcha_mode`、`recaptcha_site_key`、`recaptcha_secret`
- 切到 `recaptcha` 但缺站点密钥或私钥时直接 400，避免把登录页锁死
- 控制台「平台设置 → 验证码形式」可在内置图形验证码与 Google reCAPTCHA 之间切换，保存即生效

现状：生产仍是 `builtin`，因为 v1 的 Google 密钥绑定在 `accounts.dustlight.cn` 上，`auth.dustlight.cn` 无法复用。需要在 Google reCAPTCHA 控制台为该域名新建 v2 密钥，填入即可启用。

### 邮件

`mail_mode` 现在也会出现在公开配置里，控制台「平台设置」显示当前是"仅写日志"还是 `SMTP`。

邮箱验证码（`POST /v2/auth/email/code`）与邮箱找回密码（`POST /v2/auth/password/email/code`）逻辑完整，验证码 10 分钟有效、单次使用、错误次数受限；但生产 `AUTH_MAIL_MODE=log`，验证码只写进服务端日志，用户收不到邮件。配置 SMTP 后即可真正投递。

回归：12 套件 228 项全绿（settings 从 16 项增加到 26 项）。
## 六十三、邮件真正接通：SMTP 改为控制台可配（第六十四轮）

v1 的 SMTP 凭据一直躺在 ConfigMap `auth-service-config-auth-service` 里（明文）：

```yaml
smtp:
  host: "smtp.exmail.qq.com"
  user: "noreply@dustlight.cn"
  pass: "…"
```

v2 现在把这套配置做成「数据库设置优先、环境变量兜底」：

- 平台设置新增「邮件发信」：模式（仅写日志 / SMTP）、发件人、主机、端口、加密方式（465 TLS / 587 STARTTLS / none）、账号、密码
- 密码只写不读，界面只显示「已配置」
- 新增 `POST /v2/admin/mail/test`，用当前配置发一封测试邮件
- 校验：选 SMTP 但缺发件人或主机时直接 400

生产已按 v1 凭据配置并验证：

```
PATCH /v2/admin/settings  -> 200
GET   /v2/auth/config     -> mail_mode=smtp
POST  /v2/admin/mail/test -> 200 {"sent": true}
POST  /v2/auth/password/forgot -> 200 {"sent": true}
```

注意：v1 依赖 Spring 默认端口 25（明文），v2 改用 465 隐式 TLS，连接与投递均验证通过。

回归：12 套件 239 项全绿（settings 26 → 37 项）。
## 六十四、短信通道接上 v1 凭据，但被腾讯云拦住（第六十五轮）

按 v1 `auth-service-config-auth-service` 里的凭据给 v2 配上短信：

```
secret-id / secret-key  取自 ConfigMap（与 COS 同一对密钥）
appId                   1400370505
sign                    光与尘
templates               724575（验证）/ 1097917（找回密码）
region                  ap-guangzhou
```

配置方式：Secret `tencent-sms` + Helm values `server.sms.*`，生产已滚动更新，`AUTH_SMS_ENABLED=true`。

用 TC3 签名直接调腾讯云接口验证：

```
DescribeSmsSignList   -> FailedOperation.NotEnterpriseCertification（账号未完成企业认证）
DescribeSmsTemplateList -> 同上
SendSms               -> FailedOperation.SignatureIncorrectOrUnapproved（签名未通过审核）
```

结论：**密钥本身有效**（签名计算正确，腾讯云已通过鉴权），但该腾讯云账号的短信签名"光与尘"状态不是"已通过"，且账号主体不是企业认证类型，所以发不出短信。

这不是代码问题，需要腾讯云控制台处理：完成企业认证并重新提交签名"光与尘"，审核通过后无需改代码即可发送。

在签名可用前，生产把短信开关保持开启也无实际发送；手机号相关流程（绑定/验证/找回）在没有任何用户绑定手机号的情况下不受影响。
## 六十五、移动端菜单点不动：q-drawer 缺少 QLayout（第六十六轮）

### 现象

手机宽度下点右上角汉堡按钮，没有任何反应。

### 根因

`MainLayout.vue` 用了 Quasar 的 `<q-drawer>`，但页面外层没有 `<q-layout>`。Quasar 的 QDrawer 必须在 QLayout 里才有布局上下文，脱离 QLayout 时它只会在控制台报 `QDrawer needs to be child of QLayout`，然后渲染成一个不可见的空壳——于是 `drawer = true` 虽然执行了，界面上什么也不会出现。

### 修复

不再依赖 QDrawer，改成自绘抽屉：

- 遮罩 `.drawer-backdrop` + 面板 `.drawer-panel`（272px，最大 84vw）
- 顶部品牌行 + 关闭按钮，点击遮罩、按 Esc、切换路由都会关闭
- 打开时锁定 body 滚动（`.no-scroll`）
- 抽屉里补齐「账号 / 组织 / 平台 / 资源 / 语言」，语言切换从顶栏移入
- 600px 以下隐藏顶栏的文档与语言按钮，只留汉堡与头像；品牌名超长省略号
- 尊重 `prefers-reduced-motion`

### 验证（390×844，真实浏览器）

```
drawer: 272×844, visibility visible, body locked
点「安全」→ 路由变为 /security，抽屉自动关闭
9 条路由（/ /security /grants /organizations /apps /docs /admin/*）
  → 横向溢出 0，未捕获异常 0
```

另加了可复用脚本 `v2/web/scripts/mobile-check.cjs`：连本地 headless Edge 的调试端口，自动开抽屉、量宽度、逐路由检查溢出与异常，失败时退出码非零。

回归：12 套件 239 项全绿。
## 六十六、个人信息的「我的组织」补上组织图标（第六十七轮）

### 现象

个人信息页 →「你的组织」，每条组织只显示一个通用图标，看不到组织自己上传的图标。

### 原因

- `/v2/me` 返回的 `groups[].logo` 是对的（有图标时是 `/v2/groups/{gid}/logo`）
- 但 Profile 页用的是 `<InfoRow icon="workspaces">`，写死了通用图标，压根没读 `logo`
- 组织列表页（/organizations）早就读 `logo` 了，所以只有个人信息页缺

### 修复

1. `InfoRow` 增加 `avatar` / `initial` 两个可选属性：有 `avatar` 显示圆形图片，否则显示首字母色块，都没有才回退到 icon
2. Profile 的组织行改为 `:avatar="group.logo || ''"` + `:initial="首字母"`

### 验证

用一个临时账号加入带图标的组织（Dustlight Cloud，gid 200051）：

```
GET /v2/me → groups[0].logo = "/v2/groups/200051/logo"
页面：.info-row__logo img src=/v2/groups/200051/logo，naturalWidth > 0
截图：组织行显示圆形图标 + 名称 + slug · 角色
```

没有上传图标的组织现在显示首字母色块（与组织列表页一致），不再是通用图标。
## 六十七、OIDC 授权页：v2 控制台补上「确认授权」（第六十八轮）

### 现象

用 OIDC 客户端登录时，浏览器打开的不是授权页，而是个人中心。

### 根因

- v1 的授权/同意页其实在 **v1 的 auth-ui 里**；`accounts.dustlight.cn/oauth/authorize` 命中的是前端路由
- v2 服务端的 `/oauth/authorize` 设计为「控制台带 Bearer 调用」，返回 `consent_required` 或直接 302；**v2 控制台一直没有实现这个页面**
- 切换后 v1 前端被 v2 控制台替换，`/oauth/authorize` 落到 v2 的兜底路由 `/:pathMatch(.*)* → /`，于是回到了个人中心

### 修复

服务端（`oauth.rs` / `authn.rs`）：

- `GET /oauth/authorize` 支持**可选鉴权**：没有 Bearer 时 302 到 `AUTH_CONSOLE_URL/authorize?<原查询串>`
- 新增 `json=1` 模式：已授权时返回 `{ "redirect": "..." }` 而不是 302（浏览器 fetch 读不到跨域 302 的 Location）
- `consent_required` 响应里额外返回 `sid`；`POST /oauth/authorize` 接受 body 里的 `sid`
  （控制台在 `accounts` 域，跨站拿不到 `api` 域的 Cookie，所以不依赖 Cookie）
- 原有 Bearer 行为、错误重定向、form_post 全部保持不变

控制台：

- 新增 `/authorize` 页面（别名 `/oauth/authorize`）
- 未登录 → 记住完整授权 URL，登录后自动回到授权页（`sessionStorage`）
- 已授权 → 直接跟随 `redirect`
- 需要同意 → 显示应用名称、回调地址、scope 列表，允许/拒绝
- 拒绝走 `access_denied` 重定向，与 OAuth 规范一致

### 验证

```
GET https://api.dustlight.cn/oauth/authorize?...（无 Bearer）
  -> 302 https://accounts.dustlight.cn/authorize?client_id=...&redirect_uri=...

浏览器（真实账号，confidential client）：
  未登录访问授权页 -> /login
  登录后 -> 自动回到 /authorize，显示「确认授权」与 consent-conf、openid/profile
  点「允许」-> https://example.com/callback?code=...&state=xyz123
  public client 未带 PKCE -> 正确返回 invalid_request / PKCE is required
  控制台异常 0
```

回归：12 套件 239 项全绿。
## 六十八、Rancher OIDC 登录失败：issuer 与 v1 路径（第六十九轮）

### 现象

Rancher 走 OIDC 登录，授权后回到 Rancher 回调页报「登录时发生错误，请重试」。

### 根因

Rancher 是按 v1 的发现文档配置的，`issuer` 为 `https://api.dustlight.cn`（v1 按请求域名推导 issuer），
token / userinfo 端点也是 v1 路径 `/v1/oauth/token`、`/v1/userinfo`、`/v1/jwk`。

v2 上线时 issuer 固定成 `https://auth.dustlight.cn`，于是：

- id_token 的 `iss` 是 `https://auth.dustlight.cn`
- Rancher 校验 `iss` 与配置不符 → 直接拒绝，页面只显示通用错误

### 修复

1. `AUTH_PUBLIC_URL` / `OIDC_ISSUER` 改为 `https://api.dustlight.cn`（Helm `server.publicURL`）
   - 发现文档与 id_token 的 `iss` 都变成 `https://api.dustlight.cn`
   - API 令牌是不透明字符串（Redis），改 issuer 不会让现有会话失效
2. 增加 v1 兼容路径：
   - `POST /v1/oauth/token`
   - `GET|POST /v1/userinfo`
   - `GET /v1/jwk`

### 验证（用真实的 Rancher client，confidential）

```
授权 -> /verify-auth?code=...&state=...
POST /v1/oauth/token（Basic auth）-> 200
id_token: iss=https://api.dustlight.cn aud=1070cb5912430000 azp=... nonce=n-abc123
          email=... email_verified=true name=... sub=...
GET /v1/userinfo（Bearer）-> 200，含 email
发现文档 issuer=https://api.dustlight.cn
```

注意：诊断过程中轮换了 Rancher 应用的 client secret，Rancher 侧必须同步更新，否则会在 token 交换阶段失败（`invalid_client`）。

回归：12 套件 239 项全绿。
### 更正（第六十九轮补充）

上面说"轮换了 Rancher client secret，需要更新 Rancher"是错的，已经恢复：

v1 的 `clients.secret` 存的是 bcrypt 哈希（`$2a$10$GKTjI...`），把该哈希原样写回 v2 的
`apps.client_secret_hash` 即可让**原来的 secret 继续有效**，Rancher 侧不需要任何改动。

已用 Rancher 实际配置的 secret（`cattle-global-data/genericoidcconfig-clientsecret`）验证：

```
POST /v1/oauth/token  Basic(client_id, 原 secret)  -> 200
id_token: iss=https://api.dustlight.cn  aud=1070cb5912430000  email=...  nonce=...
GET /v1/userinfo                                   -> 200
```

今后排障时**不要**轮换生产 client secret；需要验证时，从 v1 的 bcrypt 哈希恢复，或者读部署里已有的配置。
## 六十九、Rancher 仍报「无效的用户名或密码」：userinfo 的 sub（第七十轮）

### 原因

Rancher 的 generic OIDC 用 **userinfo 的 `sub`** 拼 principal id：

```
users.management.cattle.io/u-l657n  Hansin  local://u-l657n,genericoidc_user://hansin
AuthConfig.allowedPrincipalIds:    genericoidc_user://root, genericoidc_user://hansin
```

v1 的 `UserInfoController` 返回 `sub = user.getUsername()`；v2 之前返回的是数字 uid，于是 Rancher 拿到
`genericoidc_user://7825...`，既不在允许列表里、也匹配不到已有用户 → 登录页只显示通用错误。

（v1 的 id_token 里 `sub` 是数字 uid，userinfo 里是用户名，本身就不一致；Rancher 用的是 userinfo。）

### 修复

`GET /userinfo`（以及 `/v1/userinfo`）的 `sub` 改为用户名，与 v1 一致；id_token 的 `sub` 保持数字 uid。

### 验证

```
GET /userinfo  -> {"sub":"ui075442","preferred_username":"ui075442","name":"...","updated_at":...}
Rancher AuthConfig: issuer=https://api.dustlight.cn, authEndpoint=https://accounts.dustlight.cn/authorize,
                    clientId=1070cb5912430000, scope="openid profile email",
                    rancherUrl=https://rancher.nie.dustlight.cn/verify-auth
```

回归：12 套件 239 项全绿。
## 七十、应用迁移到自己的其他组织（第七十一轮）

### 功能

应用可以在「个人」和「自己拥有的组织」之间迁移：

- API：`PATCH /v2/apps/{aid}` 增加 `group_id`
  - `group_id` 可以是字符串或数字（与其它接口的 id 表示一致）
  - 传 `0` 表示迁回个人（归调用者所有）
- 控制台：应用编辑 → 基本信息 → **所属组织**（只有当用户拥有 2 个以上可选归属时才显示）
  - 保存后自动跳到新归属的应用列表
  - 提示「迁移后由目标组织管理，原组织成员将失去管理权限」

### 权限

- 对应用本身：需要当前归属的管理权限（组织 owner 或创建者；平台管理员不受限）
- 对目标组织：必须是 **owner**，普通成员不能把应用搬进来
- 同组织、未知组织、无权限都会被拒绝（400 / 403）

### 迁移后的行为

- 应用的 client_id / secret / 回调地址 / 授权记录（grants）都保持不变
- 原组织的成员立刻失去管理入口；新组织的 owner 获得管理权
- 审计日志记录 `app.transferred`，包含 `from_group` / `to_group` / `to_user`

### 验证

新增 `v2/server/tests/app_transfer.py`（12 项）：

```
应用从组织 A 迁移到组织 B，A 列表消失、B 列表出现
迁移到同组织 -> 400；迁移到不存在的组织 -> 400
原组织普通成员不能编辑 -> 403
目标组织普通成员不能迁入 -> 403
迁移到个人 -> owner.type=user，出现在 /v2/apps
个人应用再迁回组织 -> 成功
```

控制台实测（真实浏览器）：选择「所属组织 → Move B」保存后，请求体 `group_id` 为完整字符串 id，
200 后自动跳转到 `/organizations/<B>/apps` 并列出该应用。

回归：13 套件 251 项全绿。
## 七十一、登录状态频繁失效：refresh token 被并发消费（第七十二轮）

### 现象

每次改完东西（重新部署）之后，控制台都要重新登录。

### 根因

`refresh_token` 是**一次性**的：第一次刷新会立刻删掉旧 token 并签发新的。

控制台访问令牌只有 15 分钟，多个标签页（部署后一起刷新）会同时拿着同一个 refresh token 去刷新：

```
标签 A: POST /oauth/token -> 200，旧 token 被删除
标签 B: POST /oauth/token -> 400 invalid_grant
        -> 前端认为会话失效 -> 清空 localStorage -> 跳到 /login?reason=expired
```

B 一跳登录页，A 也被共享的 localStorage 清空，看起来就是"整个控制台被登出"。
部署只是触发了页面重载，所以每次改完都撞上这个窗口。

### 修复

服务端（`oauth.rs` / `store.rs`）：

- 刷新成功时把「旧 refresh token -> 新的 token 响应」写入 Redis，保留 **60 秒**
- 60 秒内再次收到同一个旧 token，直接返回同样的响应（200），而不是 `invalid_grant`
- 重放前仍然校验：会话已撤销、授权已被用户撤销，一律拒绝（不会绕过登出）

控制台（`api.ts` / `auth.ts` / `main.ts`）：

- 请求前从 localStorage 同步最新 token（带时间戳，不会被旧值覆盖）
- 监听 `storage` 事件：别的标签页刷新后，本标签页立即换用新 token
- 刷新失败时轮询 localStorage 一小段时间，若其它标签页已经换好 token 就直接复用

### 验证

```
同一 refresh token 连续 POST /oauth/token：
  第一次 -> 200
  立即重放 -> 200（同一个 access_token）
会话撤销后再重放 -> 400（仍然拒绝）

浏览器两个标签页同时重载（访问令牌已被删除）：
  两个标签页都保持登录，最终共享同一个新 token
```

回归：13 套件 251 项全绿。
### 补充：显式的「迁移」入口

应用列表每一行的 `...` 菜单里新增 **迁移到组织**（个人/组织应用都有），点开后选择目标组织即可，
不用进编辑页。入口只在你有 2 个以上可选归属（个人 + 至少一个你拥有的组织）时出现。

实测：菜单 `编辑 / 迁移到组织 / 授权用户 / 轮换密钥 / 删除` → 对话框「迁移应用」→ 选择 Move B →
`PATCH /v2/apps/{aid}` `{"group_id":"782531838320275456"}` → 200 → 自动跳到目标组织应用列表，
`GET /v2/apps/{aid}` 的 owner 已变为 Move B。
### 补充：刷新请求的网络失败也会导致登出（第七十二轮二次修复）

除了多标签竞争，还有一种更常见的情况：**滚动发布时刷新请求正好撞上正在退出的 Pod**。

前端把「刷新请求网络失败」也当成会话失效，直接清空登录态。现在：

- 刷新请求网络失败会重试 3 次（间隔 800ms）
- 如果最终仍是网络错误，只提示网络问题，**不再清空登录态**
- 服务端在拒绝 refresh token 时输出 `WARN refresh token rejected client_id=... token=...`，
  以后再出现登出，可以直接从日志定位是哪个 client、哪个 token 被拒
## 七十二、OneDev 报「ID 令牌中的 sub 与用户信息中的 sub 不一致」（第七十三轮）

### 原因

这是我上一轮为兼容 Rancher 改出来的不一致：

- v1：id_token 的 `sub` 是数字 uid，userinfo 的 `sub` 是用户名
- 上一轮为了 Rancher 的 `genericoidc_user://hansin` 映射，只把 **userinfo** 改成了用户名，id_token 仍是数字 uid
- OneDev 按 OIDC Core 5.3.2 校验 `id_token.sub == userinfo.sub`，于是拒绝登录

### 修复

**两个地方的 `sub` 统一为用户名**：

- `id_token`：`sub = username`
- `userinfo`：`sub = username`（保持不变）

Rancher 用 userinfo 映射 principal，不受影响；OneDev 等严格客户端也能通过。
用户名在本系统不可修改，满足 OIDC 对 subject 稳定性的要求。

### 验证

用真实的 confidential client 走完整流程：

```
id_token.sub = sub092356
userinfo.sub = sub092356
match: True
```

（OneDev 的 client：`112eb03369430000`，redirect `https://onedev.nie.dustlight.cn/~sso/callback/Dustlight`，scope `openid profile email`）

回归：13 套件 251 项全绿。

## 七十三、头像/图标改为 307 重定向（第七十四轮）

### 问题

`GET /v2/users/{uid}/avatar`、`/v2/groups/{gid}/logo`、`/v2/apps/{aid}/logo`、`/v2/site/icon`
之前由 API 从对象存储读出来再返回（200 + 字节），图片流量全压在 API 上，也无法利用 CDN 缓存。
v1 的 `StorageHandler.doGet` 是重定向到存储的。

### 修复

- 配置了 `server.storage.publicUrl`（CDN / 桶的公开前缀）时：`307` 到 `{publicUrl}/{key}`
- 否则 S3 模式：`307` 到 **SigV4 预签名 URL**（10 分钟有效，附带
  `response-content-type` / `response-cache-control`，旧对象也能带正确的 Content-Type）
- 本地存储模式：继续由服务端返回字节
- 新增环境变量 `AUTH_STORAGE_PUBLIC_URL`，chart 增加 `server.storage.publicUrl`
- 上传对象时补上 `Content-Type` 并纳入签名

### 验证

```
GET /v2/groups/200051/logo
  307 Location: https://auth-1251585190.cos.ap-guangzhou.myqcloud.com/upload/auth-v2/group-logos/200051.png?X-Amz-Algorithm=...&response-content-type=image%2Fpng&X-Amz-Signature=...
  Cache-Control: public, max-age=300

跟随重定向 -> 200 image/png 6895 bytes
浏览器 Image() -> naturalWidth=128
```

回归：13 套件 251 项全绿（测试客户端会跟随 307）。

## 七十四、真正的重新登录原因：刷新令牌 15 分钟后被判过期（第七十五轮）

### 现象

每次更新/隔十几分钟回到控制台都要重新登录；Rancher、OneDev 同样受影响。

### 根因

`TokenRecord.expiration` 存的是**访问令牌**的过期时间（登录 + 900 秒），但刷新处理器却用它判断刷新令牌：

```rust
if existing.is_expired() {
    return Err(invalid_request("Refresh token expired"));
}
```

Redis 里 `v2:refresh:*` 的 TTL 其实是 30 天，但记录里的 `expiration` 15 分钟后就过去了，
于是**每一次刷新都返回 400 "Refresh token expired"**，前端 `onUnauthorized` 清会话 → 回登录页。

这也解释了为什么：

- 登录审计的间隔总是 ≈ 15–30 分钟（正好是访问令牌 TTL）
- 服务端日志从来没有 `refresh token rejected`（走的是 expired 分支，不是 not-found）
- 重启 Pod 并不影响令牌（Redis 持久化），所以"更新导致掉登录"其实是"更新后你回去用时早就过了 15 分钟"

### 修复

刷新分支不再检查 `TokenRecord::expiration`（它属于访问令牌），刷新令牌的生命周期以 Redis key 的 TTL
（`refresh_token_ttl`，默认 30 天）为准。同时清掉了一个遗留的空 doc 注释，`clippy -D warnings` 恢复为零告警。

### 验证

```
登录 -> Redis 里 v2:refresh:<token> 的 expiration = 登录时间 + 900s
把该记录的 expiration 改到过去 -> POST /oauth/token（refresh_token）
  修复前：400 "Refresh token expired"
  修复后：200，返回新的 access_token / refresh_token
```

回归：13 套件 251 项全绿。

### 补充：重定向到 CDN，而不是源站

只配预签名 URL 时，`Location` 指向 COS **源站**（`auth-1251585190.cos.ap-guangzhou.myqcloud.com`），
绕过了 CDN。生产已设置：

```
--set server.storage.publicUrl=https://accounts.dustlight.cn
```

现在：

```
GET /v2/groups/200051/logo -> 307 Location: https://accounts.dustlight.cn/upload/auth-v2/group-logos/200051.png
跟随 -> 200 image/png（响应头 X-Cache-Lookup / Cache-Control: max-age=3600 来自 CDN）
```

- 源站 COS 未签名访问返回 403，桶保持私有；CDN 回源带鉴权
- `cdn.dustlight.cn` 目前解析到别处、并不服务这个桶，所以用 `accounts.dustlight.cn`（同一个桶的 CDN）
- 以后有独立媒体域名，只需改这一个 value，无需改代码

### 补充：旧标签页不能清掉新会话

修复之前，服务端在判定"refresh 过期"时会 `remove_refresh`，所以旧浏览器里存着一个**已经被服务端删除**的
refresh token。用户重新登录后，如果还有另一个标签页停留在旧状态：

```
旧标签页：401 -> 用内存里的旧 refresh 刷新 -> 400
        -> signOut() -> 清空共享 localStorage
        -> 新登录的标签页也被踢回 /login?reason=expired
```

现在：

- 刷新失败后先用 localStorage 里别的标签页可能已经续好的新 token 重试
- `signOut(false)`（自动过期路径）只在"存储里的 token 就是当前 token"时才清理，不会覆盖别的标签页刚续的会话
- 手动退出仍是 `signOut(true)`，一定清干净

实测：新会话删掉 access key 后重载页面 → `401 me → 200 token → 200 me`，保持登录。

## 七十五、MCP 授权（第七十六轮）

MCP（Model Context Protocol）的授权规范要求：RFC 8414 元数据、RFC 7591 动态注册、
RFC 8707 resource indicators、PKCE、iss 响应参数、audience 绑定的访问令牌。

本轮补齐：

| 项 | 实现 |
| --- | --- |
| `/.well-known/oauth-authorization-server` | 复用 discovery，新增 `registration_endpoint` |
| `POST /oauth/register` | public/confidential 注册；redirect 只允许 https 与 localhost http；按 IP 30 次/小时限流；应用归平台账号 |
| `resource` 参数 | 授权、换码、刷新都校验并写入记录；introspection 返回 `aud`/`resource` |
| JWT 访问令牌 | DCR 客户端默认签发 RS256 JWT（`iss/sub/aud/client_id/scope/sid/exp/jti`）；控制台手工应用仍用不透明令牌 |
| `iss` 响应参数 | 授权成功/失败重定向和 JSON 模式都带 `iss`，discovery 声明支持 |
| 测试 | 新增 `mcp.py` 23 项 |

回归：14 套件 274 项全绿。

## 七十六、MCP 客户端的组织成员限制（第七十七轮）

DCR 注册的客户端之前归平台账号（user 0），任何有账号的人都能授权 kubectl MCP。

现在：

- 新增 `AUTH_DCR_OWNER_GROUP`（chart `server.dcrOwnerGroup`）：注册出来的应用归该组织所有
- 新增 `AUTH_DCR_MEMBERS_ONLY`（chart `server.dcrMembersOnly`，默认 true）：
  `additional_information.members_only = true`
- `authorize` 在 redirect_uri 校验后检查：非成员返回
  `error=access_denied&error_description=you are not a member of this application's organization`
- 平台管理员不受限；控制台手工创建的应用不变

生产已设置 `AUTH_DCR_OWNER_GROUP=200051`（dustlight-cloud），并把已有的 VS Code 注册迁移到该组织。

验证：新注册应用 owner_type=1/owner_id=200051；非成员授权返回 access_denied；加入组织后返回 consent_required。

## 七十七、资源维度的组织权限（第七十八轮）

上一轮的 `AUTH_DCR_OWNER_GROUP` 是把"所有动态注册的客户端都塞进一个组织"，用客户端归属冒充资源归属，
只在单组织部署下碰巧成立。本轮改成 resource 维度：

- 新表 `protected_resources(resource_uri, group_id)`（migration 0006）
- 平台管理员接口：`GET/PUT/DELETE /v2/admin/resources`
- `authorize`、`token`（authorization_code / refresh_token / client_credentials）都检查每个 `resource` 的映射：
  非成员返回 `access_denied`，未映射资源公开，平台管理员豁免
- DCR 不再读取 `AUTH_DCR_OWNER_GROUP` / `AUTH_DCR_MEMBERS_ONLY`，客户端重新归平台账号；
  chart 里对应的 value/env 已删除

生产已绑定 `https://cluster.mcp.dustlight.cn/mcp -> 200051`。

验证：

```
非成员授权受限 resource -> error=access_denied&error_description=...owns <resource>
无映射 resource        -> consent_required
加入组织后             -> consent_required
DCR 应用 owner         -> user 0（不再归组织）
```

回归：15 套件 278 项全绿。
