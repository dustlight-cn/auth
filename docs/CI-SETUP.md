# GitLab Runner / Registry 接入清单

> 现状：`.gitlab-ci.yml` 已就绪（test → image → deploy 三段），但集群里没有 Runner、也没有
> Registry 凭据，所以镜像构建与自动部署还停在"本地 kaniko + k3s 导入"的方式。
> 下面是把 CI 真正跑起来需要的全部信息与步骤，给齐后可以一次接通。

## 一、需要你提供的信息

| 变量 | 用途 | 从哪里拿 |
| --- | --- | --- |
| `CI_REGISTRY` | 镜像仓库地址 | GitLab 项目 → Settings → CI/CD → Runners/Registry，形如 `registry.gitlab.com` 或自建 `gitlab.example.com:5050` |
| `CI_REGISTRY_IMAGE` | 仓库路径前缀 | 同上 |
| `CI_REGISTRY_USER` / `CI_REGISTRY_PASSWORD` | 推镜像凭据 | 建议用 Deploy Token（read_registry + write_registry），不要用个人密码 |
| `RUNNER_TOKEN` | 注册 Runner | 项目/群组 → Settings → CI/CD → Runners → New runner |
| `KUBE_CONFIG` | deploy 阶段操作集群 | 一个有 `dustlight` 命名空间权限的 kubeconfig（base64） |

## 二、在集群里安装 Runner（Kubernetes executor）

```bash
kubectl create namespace gitlab-runner

kubectl -n gitlab-runner create secret generic runner-token \
  --from-literal=runner-registration-token="$RUNNER_TOKEN"

helm repo add gitlab https://charts.gitlab.io
helm repo update

helm -n gitlab-runner install gitlab-runner gitlab/runner \
  --set gitlabUrl=https://gitlab.example.com/ \
  --set rbac.create=true \
  --set runners.privileged=false \
  --set runners.config="$(cat <<'EOF'
concurrent = 4
[[runners]]
  [runners.kubernetes]
    namespace = "gitlab-runner"
    image = "alpine:3.20"
    cpu_request = "200m"
    memory_request = "256Mi"
    [runners.kubernetes.pod_security_context]
      run_as_non_root = true
EOF
)"
```

说明：

- **不要用 docker:dind**（需要 privileged，且这个集群没有；我们的 CI 里 `image:*` 作业用的是 dind）。改用 **kaniko**（集群里已经在用），把 `image:server`/`image:web` 两个作业改成：

  ```yaml
  image:server:
    stage: image
    image: gcr.io/kaniko-project/executor:v1.23.2-debug
    script:
      - /kaniko/executor --context "$CI_PROJECT_DIR/v2/server" --dockerfile "$CI_PROJECT_DIR/v2/server/Dockerfile"
        --destination "$SERVER_IMAGE:$CI_COMMIT_SHORT_SHA" --destination "$SERVER_IMAGE:latest"
    before_script:
      - mkdir -p /kaniko/.docker
      - echo "{\"auths\":{\"$CI_REGISTRY\":{\"username\":\"$CI_REGISTRY_USER\",\"password\":\"$CI_REGISTRY_PASSWORD\"}}}" > /kaniko/.docker/config.json
  ```

- Runner 的 `image` 用 `alpine:3.20` 即可（`test:*` 作业各自声明了镜像）。

## 三、接通前的自检（在集群里跑）

```bash
# 1. 集群能否访问 registry（用集群内的 pod 测，不要用你的电脑）
kubectl -n gitlab-runner run reg-check --rm -it --image=curlimages/curl --restart=Never -- \
  curl -s -o /dev/null -w '%{http_code}\n' https://$CI_REGISTRY/v2/

# 2. Runner 是否注册成功
kubectl -n gitlab-runner logs deploy/gitlab-runner | grep -i "registered"

# 3. CI 变量是否齐全（GitLab 页面）
#    Settings → CI/CD → Variables：CI_REGISTRY_USER / CI_REGISTRY_PASSWORD / KUBE_CONFIG
```

三项都通过后：

1. 推一次代码，`test:server`、`test:web`、`test:api` 应自动跑；
2. 手动触发 `image:server` / `image:web`，确认镜像推到 Registry；
3. 手动触发 `deploy:dev`，确认 `dustlight` 的 Pod 换成新镜像（该作业会把 pullPolicy 切回 IfNotPresent）。

## 四、没有 Runner 时的替代（当前方式）

```bash
# 构建（集群内 kaniko）
kubectl -n agent apply -f v2/deploy/k8s/kaniko-server.yaml     # 见 build-images.sh
# 导入到 k3s 并滚动更新
kubectl -n agent exec deploy/img-import -- /usr/local/bin/k3s ctr -n k8s.io images import /workspace/images/auth-server.tar
kubectl -n dustlight rollout restart deploy/auth-v2-auth-server
```

`v2/deploy/build-images.sh` 就是这条路径的封装，和 `sweep.sh` 一起构成了无 Runner 时的完整交付链路。