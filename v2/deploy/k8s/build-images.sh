#!/bin/bash
# Build the v2 images and put them into the node containerd store.
#
# This is the "no external registry" path used before GitLab CI is wired up:
#   1. kaniko builds the Dockerfiles into docker-archive tars on the workspace PVC;
#   2. a privileged pod runs `k3s ctr images import` against the host containerd socket;
#   3. the deployments reference auth/server:<tag> / auth/web:<tag> with imagePullPolicy: Never.
#
# With GitLab CI you drop steps 2-3: kaniko pushes to $CI_REGISTRY_IMAGE and the deployments
# pull from the registry instead.
#
# Usage: ./build-images.sh [tag]
set -euo pipefail
TAG="${1:-v2-dev}"
NS=agent

echo "== building images with kaniko =="
kubectl -n "$NS" delete pod kaniko-server kaniko-web --ignore-not-found >/dev/null 2>&1 || true
for app in server web; do
  kubectl -n "$NS" apply -f - <<YAML
apiVersion: v1
kind: Pod
metadata: {name: kaniko-$app, namespace: $NS}
spec:
  nodeSelector: {kubernetes.io/hostname: node-3}
  restartPolicy: Never
  containers:
    - name: kaniko
      image: gcr.io/kaniko-project/executor:latest
      args:
        - "--context=dir:///workspace/auth/v2/$app"
        - "--dockerfile=/workspace/auth/v2/$app/Dockerfile"
        - "--destination=auth/$app:$TAG"
        - "--no-push"
        - "--tar-path=/workspace/images/auth-$app.tar"
        - "--verbosity=info"
      resources: {requests: {cpu: 2, memory: 2Gi}, limits: {cpu: "4", memory: 6Gi}}
      volumeMounts: [{name: workspace, mountPath: /workspace}]
  volumes:
    - {name: workspace, persistentVolumeClaim: {claimName: workspace}}
YAML
done
kubectl -n "$NS" wait --for=condition=Ready pod/kaniko-server pod/kaniko-web --timeout=600s >/dev/null
for app in server web; do
  kubectl -n "$NS" logs -f "kaniko-$app" | tail -1
done

echo "== importing into the node containerd store =="
# a Deployment (not a Pod) so it keeps running between builds; `Never` pods finish and
# silently break later imports
kubectl -n "$NS" apply -f - <<YAML
apiVersion: apps/v1
kind: Deployment
metadata: {name: img-import, namespace: $NS, labels: {app: img-import}}
spec:
  replicas: 1
  strategy: {type: Recreate}
  selector: {matchLabels: {app: img-import}}
  template:
    metadata: {labels: {app: img-import}}
    spec:
      nodeSelector: {kubernetes.io/hostname: node-3}
      containers:
        - name: ctr
          image: nginx:1.27-alpine
          command: ["sleep", "86400"]
          securityContext: {privileged: true}
          volumeMounts:
            - {name: run, mountPath: /run}
            - {name: k3s, mountPath: /usr/local/bin/k3s}
            - {name: workspace, mountPath: /workspace}
      volumes:
        - {name: run, hostPath: {path: /run}}
        - {name: k3s, hostPath: {path: /usr/local/bin/k3s, type: File}}
        - {name: workspace, persistentVolumeClaim: {claimName: workspace}}
YAML
kubectl -n "$NS" rollout status deploy/img-import --timeout=120s >/dev/null
for app in server web; do
  kubectl -n "$NS" exec deploy/img-import -- /usr/local/bin/k3s ctr -n k8s.io images import "/workspace/images/auth-$app.tar"
done

echo "== restarting the deployments =="
kubectl -n "$NS" rollout restart deploy/auth-server-v2 deploy/auth-web
kubectl -n "$NS" rollout status deploy/auth-server-v2 --timeout=180s
kubectl -n "$NS" rollout status deploy/auth-web --timeout=120s
echo "done: auth/server:$TAG auth/web:$TAG"