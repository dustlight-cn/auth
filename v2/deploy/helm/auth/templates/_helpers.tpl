{{- define "auth.name" -}}
{{- default .Chart.Name .Values.nameOverride | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{- define "auth.fullname" -}}
{{- if .Values.fullnameOverride -}}
{{- .Values.fullnameOverride | trunc 63 | trimSuffix "-" -}}
{{- else -}}
{{- printf "%s-%s" .Release.Name (include "auth.name" .) | trunc 63 | trimSuffix "-" -}}
{{- end -}}
{{- end -}}

{{- define "auth.labels" -}}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version | replace "+" "_" }}
{{ include "auth.selectorLabels" . }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
{{- end -}}

{{- define "auth.selectorLabels" -}}
app.kubernetes.io/name: {{ include "auth.name" . }}
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}

{{- define "auth.dbSecretName" -}}
{{- if .Values.postgres.auth.existingSecret -}}{{ .Values.postgres.auth.existingSecret }}{{- else -}}{{ include "auth.fullname" . }}-postgres{{- end -}}
{{- end -}}

{{- define "auth.redisSecretName" -}}
{{- if .Values.redis.auth.existingSecret -}}{{ .Values.redis.auth.existingSecret }}{{- else -}}{{ include "auth.fullname" . }}-redis{{- end -}}
{{- end -}}

{{- define "auth.jwtSecretName" -}}
{{- if .Values.server.jwt.existingSecret -}}{{ .Values.server.jwt.existingSecret }}{{- else -}}{{ include "auth.fullname" . }}-jwt{{- end -}}
{{- end -}}


