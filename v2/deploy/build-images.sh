#!/bin/bash
# Build the server and web images inside the cluster and import them into k3s.
#
# Run from a machine with kubectl access to the cluster (or from the devbox pod):
#   bash v2/deploy/build-images.sh [tag]
#
# The images are written to /workspace/images/auth-<app>.tar on the workspace PVC and imported
# with `k3s ctr images import`, which is how the dustlight deployment consumes them
# (imagePullPolicy: Never). Use GitLab CI with a registry instead when it is available.
set -euo pipefail

TAG="${1:-v2-dev}"
NAMESPACE="${NAMESPACE:-agent}"
APPS=(server web)

for app in "${APPS[@]}"; do
    kubectl -n "$NAMESPACE" delete pod "kaniko-$app" --ignore-not-found >/dev/null
    cat <<YAML | kubectl apply -f - >/dev/null
apiVersion: v1
kind: Pod
metadata: {name: kaniko-$app, namespace: $NAMESPACE}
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

for app in "${APPS[@]}"; do
    for _ in $(seq 1 60); do
        phase=$(kubectl -n "$NAMESPACE" get pod "kaniko-$app" -o jsonpath='{.status.phase}' 2>/dev/null || true)
        case "$phase" in Succeeded|Failed) break ;; esac
        sleep 10
    done
    if [ "${phase:-}" != "Succeeded" ]; then
        echo "kaniko-$app did not succeed (phase=${phase:-unknown}); logs:"
        kubectl -n "$NAMESPACE" logs "kaniko-$app" --tail=20 || true
        exit 1
    fi
    kubectl -n "$NAMESPACE" exec deploy/img-import -- \
        /usr/local/bin/k3s ctr -n k8s.io images import "/workspace/images/auth-$app.tar" >/dev/null
    echo "imported auth/$app:$TAG"
done

echo "built and imported: $(printf 'auth/%s:%s ' "${APPS[@]}" "$TAG")"
echo "now rollout: kubectl -n dustlight rollout restart deploy/auth-v2-auth-server deploy/auth-v2-auth-web"