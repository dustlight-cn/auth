<template>
  <AppPage :title="t('docs.title')" :subtitle="t('docs.subtitle')">
    <template #actions>
      <div class="search">
        <q-icon name="search" size="18px" />
        <input v-model="query" class="search__input" :placeholder="t('docs.search')" />
      </div>
      <a class="btn btn--secondary" :href="openapiUrl" target="_blank" rel="noopener">OpenAPI JSON</a>
    </template>

    <div v-if="loading" class="card row justify-center q-pa-lg"><q-spinner color="primary" size="26px" /></div>

    <EmptyState
      v-if="!loading && !filteredTags.length"
      icon="search_off"
      :title="t('docs.noMatch')"
      :text="t('docs.noMatchHint')"
    />

    <SectionCard
      v-for="tag in filteredTags"
      :key="tag.name"
      :title="tag.label"
      :description="`${tag.description}${tag.description ? ' 路 ' : ''}${tag.operations.length} ${t('docs.operations')}`"
      flush
    >
      <q-expansion-item v-for="op in tag.operations" :key="op.key" group dense class="doc-op">
        <template #header>
          <div class="cluster doc-row">
            <span class="method" :class="`method--${op.method}`">{{ op.method.toUpperCase() }}</span>
            <span class="doc-path">{{ op.path }}</span>
            <span class="doc-summary ellipsis">{{ op.summary }}</span>
            <span v-if="op.secured" class="chip doc-chip">{{ t("docs.secured") }}</span>
          </div>
        </template>
        <div class="doc-body">
          <div class="doc-label">{{ t("docs.parameters") }}</div>
          <div v-if="!op.parameters.length" class="row__meta">—</div>
          <div v-for="p in op.parameters" :key="p.name" class="row__meta"><code>{{ p.name }}</code> ({{ p.in }})</div>
          <div class="doc-label">{{ t("docs.request") }}</div>
          <pre class="doc-code">{{ op.request || "—" }}</pre>
          <div class="doc-label">{{ t("docs.response") }}</div>
          <pre class="doc-code">{{ op.response || "—" }}</pre>
          <div class="doc-label">{{ t("docs.curl") }}</div>
          <pre class="doc-code">{{ op.curl }}</pre>
          <div class="cluster doc-actions">
            <button class="btn btn--ghost btn--sm" @click="copyPath(op.path)">
              <q-icon name="content_copy" size="16px" />{{ t("docs.copyPath") }}
            </button>
            <button class="btn btn--ghost btn--sm" @click="copyCurl(op.curl)">
              <q-icon name="content_copy" size="16px" />{{ t("docs.copyCurl") }}
            </button>
          </div>
        </div>
      </q-expansion-item>
    </SectionCard>
  </AppPage>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { Notify } from "quasar";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import EmptyState from "../components/EmptyState.vue";
import { showError } from "../errors";
import { getApiBase } from "../api";

interface Operation {
  key: string;
  method: string;
  path: string;
  summary: string;
  parameters: Array<{ name: string; in: string }>;
  request: string;
  response: string;
  curl: string;
  secured: boolean;
}

interface TagGroup {
  name: string;
  label: string;
  description: string;
  operations: Operation[];
}

const spec = ref<any>(null);
const loading = ref(true);
const openapiUrl = computed(() => `${getApiBase()}/v2/openapi.json`);
const query = ref("");

const tagLabels: Record<string, string> = {
  auth: "认证",
  me: "个人资料",
  groups: "组织",
  apps: "应用",
  files: "文件",
  admin: "平台管理",
  oauth: "OAuth 2.1",
  oidc: "OpenID Connect",
  tokens: "令牌",
  sessions: "会话",
  docs: "文档",
  health: "健康检查",
};

const tagDescriptions: Record<string, string> = {
  auth: "注册、登录、邮箱验证与密码重置",
  me: "当前用户",
  groups: "组织与成员",
  apps: "OAuth 应用",
  files: "头像与应用图标",
  admin: "平台管理",
  oauth: "OAuth 2.1",
  oidc: "OpenID Connect",
};

function resolve(schema: any, depth = 0): any {
  if (!schema || depth > 6) return schema;
  if (schema.$ref) return resolve(spec.value?.components?.schemas?.[String(schema.$ref).split("/").pop()!], depth + 1);
  if (schema.allOf) return { allOf: schema.allOf.map((item: any) => resolve(item, depth + 1)) };
  if (schema.items) return { type: "array", items: resolve(schema.items, depth + 1) };
  return schema;
}

const tags = computed<TagGroup[]>(() => {
  if (!spec.value) return [];
  const groups = new Map<string, TagGroup>();
  for (const [path, item] of Object.entries<any>(spec.value.paths || {})) {
    for (const [method, op] of Object.entries<any>(item)) {
      const tag = (op.tags && op.tags[0]) || "other";
      if (!groups.has(tag)) {
        groups.set(tag, {
          name: tag,
          label: tagLabels[tag] || tag,
          description: tagDescriptions[tag] || "",
          operations: [],
        });
      }
      const requestSchema = op.requestBody?.content?.["application/json"]?.schema;
      const binary = op.requestBody?.content?.["image/png"]?.schema;
      const responseSchema = op.responses?.["200"]?.content?.["application/json"]?.schema;
      const auth = (op.security || []).length ? ' -H "Authorization: Bearer $TOKEN"' : "";
      const bodyArg = requestSchema ? ' -H "Content-Type: application/json" -d \'<json>\'' : "";
      groups.get(tag)!.operations.push({
        key: `${method}-${path}`,
        method: String(method),
        path,
        summary: op.summary || "",
        parameters: (op.parameters || []).map((p: any) => ({ name: p.name, in: p.in })),
        request: requestSchema ? JSON.stringify(resolve(requestSchema), null, 2) : binary ? "binary image body" : "",
        response: responseSchema ? JSON.stringify(resolve(responseSchema), null, 2) : op.responses?.["200"]?.description || "",
        curl: `curl -X ${String(method).toUpperCase()} "${location.origin}${path}"${auth}${bodyArg}`,
        secured: (op.security || []).length > 0,
      });
    }
  }
  const order = ["auth", "me", "groups", "apps", "files", "tokens", "sessions", "admin", "oauth", "oidc", "health", "docs"];
  return [...groups.values()].sort((a, b) => order.indexOf(a.name) - order.indexOf(b.name));
});

const filteredTags = computed(() => {
  const q = query.value.trim().toLowerCase();
  if (!q) return tags.value;
  return tags.value
    .map((tag) => ({ ...tag, operations: tag.operations.filter((op) => `${op.method} ${op.path} ${op.summary}`.toLowerCase().includes(q)) }))
    .filter((tag) => tag.operations.length > 0);
});

async function copyText(value: string, label: string) {
  try {
    await navigator.clipboard.writeText(value);
    Notify.create({ type: "positive", message: t("common.copied") });
  } catch {
    Notify.create({ type: "warning", message: label });
  }
}

function copyPath(path: string) {
  copyText(path, path);
}

function copyCurl(curl: string) {
  copyText(curl, curl);
}

onMounted(async () => {
  try {
    spec.value = await (await fetch(openapiUrl.value)).json();
  } catch (error) {
    showError(error);
  } finally {
    loading.value = false;
  }
});
</script>