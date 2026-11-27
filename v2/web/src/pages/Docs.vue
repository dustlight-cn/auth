<template>
  <div>
    <div class="page-head">
      <div class="page-head__main">
        <div class="page-head__title">{{ t("docs.title") }}</div>
        <div class="page-head__sub">{{ t("docs.subtitle") }}</div>
      </div>
      <div class="page-head__actions">
        <div class="search">
          <q-icon name="search" size="16px" />
          <input v-model="query" class="search__input" :placeholder="t('docs.search')" />
        </div>
        <a class="btn btn--secondary" :href="`/v2/openapi.json`" target="_blank">OpenAPI JSON</a>
      </div>
    </div>

    <div v-if="loading" class="card q-pa-lg row justify-center"><q-spinner color="primary" size="26px" /></div>

    <div v-else class="q-gutter-y-lg">
      <div v-for="tag in filteredTags" :key="tag.name" class="card">
        <div class="card__head">
          <div>
            <div class="card__title">{{ tag.name }}</div>
            <div class="card__desc">{{ tag.description }}</div>
          </div>
          <div style="flex: 1" />
          <span class="chip">{{ tag.operations.length }}</span>
        </div>
        <div>
          <q-expansion-item v-for="op in tag.operations" :key="op.key" group dense class="doc-op">
            <template #header>
              <div class="row items-center no-wrap" style="gap: 10px; width: 100%">
                <span class="method" :class="`method--${op.method}`">{{ op.method.toUpperCase() }}</span>
                <span class="doc-path">{{ op.path }}</span>
                <span class="doc-summary ellipsis">{{ op.summary }}</span>
              </div>
            </template>
            <div style="padding: 4px 20px 18px">
              <div class="doc-label">{{ t("docs.parameters") }}</div>
              <div v-if="!op.parameters.length" class="row__meta">—</div>
              <div v-for="p in op.parameters" :key="p.name" class="row__meta"><code>{{ p.name }}</code> ({{ p.in }})</div>
              <div class="doc-label">{{ t("docs.request") }}</div>
              <pre class="doc-code">{{ op.request || "—" }}</pre>
              <div class="doc-label">{{ t("docs.response") }}</div>
              <pre class="doc-code">{{ op.response || "—" }}</pre>
              <div class="doc-label">curl</div>
              <pre class="doc-code">{{ op.curl }}</pre>
            </div>
          </q-expansion-item>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { Notify } from "quasar";
import { t } from "../i18n";

interface Operation {
  key: string;
  method: string;
  path: string;
  summary: string;
  parameters: Array<{ name: string; in: string }>;
  request: string;
  response: string;
  curl: string;
}

interface TagGroup {
  name: string;
  description: string;
  operations: Operation[];
}

const spec = ref<any>(null);
const loading = ref(true);
const query = ref("");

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
  if (schema.allOf) return { allOf: schema.allOf.map((s: any) => resolve(s, depth + 1)) };
  if (schema.items) return { type: "array", items: resolve(schema.items, depth + 1) };
  return schema;
}

const tags = computed<TagGroup[]>(() => {
  if (!spec.value) return [];
  const groups = new Map<string, TagGroup>();
  for (const [path, item] of Object.entries<any>(spec.value.paths || {})) {
    for (const [method, op] of Object.entries<any>(item)) {
      const tag = (op.tags && op.tags[0]) || "other";
      if (!groups.has(tag)) groups.set(tag, { name: tag, description: tagDescriptions[tag] || "", operations: [] });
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
      });
    }
  }
  const order = ["auth", "me", "groups", "apps", "files", "admin", "oauth", "oidc"];
  return [...groups.values()].sort((a, b) => order.indexOf(a.name) - order.indexOf(b.name));
});

const filteredTags = computed(() => {
  const q = query.value.trim().toLowerCase();
  if (!q) return tags.value;
  return tags.value
    .map((tag) => ({ ...tag, operations: tag.operations.filter((op) => `${op.method} ${op.path} ${op.summary}`.toLowerCase().includes(q)) }))
    .filter((tag) => tag.operations.length > 0);
});

onMounted(async () => {
  try {
    spec.value = await (await fetch("/v2/openapi.json")).json();
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    loading.value = false;
  }
});
</script>