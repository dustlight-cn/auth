<template>
  <q-page class="q-pa-md">
    <div class="row items-center q-mb-md">
      <div>
        <div class="text-h5">{{ t("docs.title") }}</div>
        <div class="text-caption text-grey-7">{{ t("docs.subtitle") }}</div>
      </div>
      <q-space />
      <q-input v-model="query" dense filled :placeholder="t('docs.search')" style="width: 260px">
        <template #prepend><q-icon name="search" /></template>
      </q-input>
      <q-btn flat no-caps icon="download" label="OpenAPI JSON" :href="`/v2/openapi.json`" target="_blank" />
    </div>

    <div v-if="loading" class="row justify-center q-pa-lg"><q-spinner color="primary" size="32px" /></div>

    <div v-else class="q-gutter-y-md">
      <q-card v-for="tag in filteredTags" :key="tag.name" flat bordered>
        <q-card-section class="text-subtitle1">{{ tag.name }} <span class="text-caption text-grey-7">{{ tag.description }}</span></q-card-section>
        <q-separator />
        <q-expansion-item v-for="op in tag.operations" :key="op.key" :label="`${op.method.toUpperCase()} ${op.path}`" :caption="op.summary" group>
          <q-card flat>
            <q-card-section>
              <div class="text-caption text-grey-7 q-mb-xs">{{ t("docs.parameters") }}</div>
              <div v-if="!op.parameters.length" class="text-caption">—</div>
              <div v-for="p in op.parameters" :key="p.name" class="text-body2">
                <code>{{ p.name }}</code> <span class="text-grey-7">({{ p.in }})</span>
              </div>
              <div class="text-caption text-grey-7 q-mt-sm q-mb-xs">{{ t("docs.request") }}</div>
              <pre class="doc-code">{{ op.request || "—" }}</pre>
              <div class="text-caption text-grey-7 q-mb-xs">{{ t("docs.response") }}</div>
              <pre class="doc-code">{{ op.response || "—" }}</pre>
              <div class="text-caption text-grey-7 q-mb-xs">curl</div>
              <pre class="doc-code">{{ op.curl }}</pre>
            </q-card-section>
          </q-card>
        </q-expansion-item>
      </q-card>
    </div>
  </q-page>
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
  if (schema.$ref) {
    const name = String(schema.$ref).split("/").pop()!;
    return resolve(spec.value?.components?.schemas?.[name], depth + 1);
  }
  if (schema.allOf) return { allOf: schema.allOf.map((s: any) => resolve(s, depth + 1)) };
  if (schema.items) return { type: "array", items: resolve(schema.items, depth + 1) };
  return schema;
}

function describe(schema: any): string {
  if (!schema) return "";
  const resolved = resolve(schema);
  if (Array.isArray(resolved)) return JSON.stringify(resolved, null, 2);
  return JSON.stringify(resolved, null, 2);
}

const tags = computed<TagGroup[]>(() => {
  if (!spec.value) return [];
  const groups = new Map<string, TagGroup>();
  for (const [path, item] of Object.entries<any>(spec.value.paths || {})) {
    for (const [method, op] of Object.entries<any>(item)) {
      const tag = (op.tags && op.tags[0]) || "other";
      if (!groups.has(tag)) {
        groups.set(tag, { name: tag, description: tagDescriptions[tag] || "", operations: [] });
      }
      const requestSchema = op.requestBody?.content?.["application/json"]?.schema;
      const binary = op.requestBody?.content?.["image/png"]?.schema;
      const responseSchema = op.responses?.["200"]?.content?.["application/json"]?.schema;
      const parameters = (op.parameters || []).map((p: any) => ({ name: p.name, in: p.in }));
      const auth = (op.security || []).length ? " -H \"Authorization: Bearer $TOKEN\"" : "";
      const bodyArg = requestSchema ? " -H \"Content-Type: application/json\" -d '<json>'" : "";
      const curl = `curl -X ${String(method).toUpperCase()} "${location.origin}${path}"${auth}${bodyArg}`;
      groups.get(tag)!.operations.push({
        key: `${method}-${path}`,
        method: String(method),
        path,
        summary: op.summary || "",
        parameters,
        request: requestSchema ? describe(requestSchema) : binary ? "binary image body" : "",
        response: responseSchema ? describe(responseSchema) : op.responses?.["200"]?.description || "",
        curl,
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
    const response = await fetch("/v2/openapi.json");
    spec.value = await response.json();
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    loading.value = false;
  }
});
</script>

<style scoped>
.doc-code {
  background: #f5f7fa;
  border-radius: 4px;
  padding: 8px 12px;
  font-size: 12px;
  max-height: 220px;
  overflow: auto;
  margin: 0 0 8px 0;
  white-space: pre-wrap;
  word-break: break-all;
}
</style>