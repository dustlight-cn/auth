<template>
  <AppPage>
    <OrgHeader v-if="gid" :gid="gid" tab="apps">
      <template #actions>
        <button class="btn btn--primary" @click="openCreate">
          <q-icon name="add" size="18px" />{{ t("apps.new") }}
        </button>
      </template>
    </OrgHeader>
    <template v-else>
      <div class="page-head">
        <div class="page-head__text">
          <button class="btn btn--ghost btn--sm" @click="router.push('/organizations')">
            <q-icon name="arrow_back" size="16px" />{{ t("org.backToList") }}
          </button>
          <h1 class="page-title">{{ t("apps.personalTab") }}</h1>
          <p class="page-subtitle">{{ t("apps.personalHint") }}</p>
        </div>
        <div class="page-head__actions">
          <button class="btn btn--primary" @click="openCreate">
            <q-icon name="add" size="18px" />{{ t("apps.new") }}
          </button>
        </div>
      </div>
    </template>

    <SectionCard>
      <div v-if="loading" class="row justify-center q-pa-lg"><q-spinner color="primary" size="26px" /></div>
      <EmptyState v-else-if="!apps.length" icon="apps" :title="t('apps.emptyTitle')" :text="t('apps.emptyText')">
        <template #action>
          <button class="btn btn--primary" @click="openCreate">{{ t("apps.new") }}</button>
        </template>
      </EmptyState>
      <div v-else class="rows">
        <div v-for="app in apps" :key="app.aid" class="row">
          <div class="row__avatar">
            <img v-if="app.logo" :src="app.logo" alt="" />
            <span v-else>{{ app.name.slice(0, 1).toUpperCase() }}</span>
          </div>
          <div class="row__main">
            <div class="row__title">{{ app.name }}</div>
            <div class="row__meta">
              {{ app.client_id }} · {{ app.redirect_uris.length }} {{ t("apps.redirects") }} · {{ app.scopes.join(" ") }}
            </div>
          </div>
          <div class="row__side">
            <span class="chip" :class="app.status === 0 ? 'chip--success' : ''">
              <span class="chip__dot" />{{ t(app.status === 0 ? "apps.active" : "apps.disabled") }}
            </span>
            <q-btn flat dense round icon="more_horiz" size="sm">
              <q-menu anchor="bottom right" self="top right">
                <q-list class="menu">
                  <q-item clickable @click="openEdit(app)"><q-item-section>{{ t("common.edit") }}</q-item-section></q-item>
                  <q-item v-if="ownerOptions.length > 1" clickable @click="openMove(app)"><q-item-section>{{ t("apps.moveAction") }}</q-item-section></q-item>
                  <q-item clickable @click="openGrants(app)"><q-item-section>{{ t("apps.grants") }}</q-item-section></q-item>
                  <q-item v-if="!app.is_public" clickable @click="rotate(app)"><q-item-section>{{ t("apps.rotateSecret") }}</q-item-section></q-item>
                  <q-separator class="q-my-xs" />
                  <q-item clickable @click="remove(app)"><q-item-section class="text-danger">{{ t("common.delete") }}</q-item-section></q-item>
                </q-list>
              </q-menu>
            </q-btn>
          </div>
        </div>
      </div>
    </SectionCard>

    <q-dialog v-model="createDialog">
      <q-card class="dialog--wide">
        <div class="card__head">
          <div class="grow">
            <div class="card__title">{{ t("apps.new") }}</div>
            <div class="card__desc">{{ t("apps.newHint") }}</div>
          </div>
        </div>
        <div class="card__body form">
          <div class="field">
            <label class="field__label">{{ t("common.name") }}</label>
            <input v-model="form.name" class="input" placeholder="My application" />
          </div>
          <div class="field">
            <label class="field__label">{{ t("common.description") }}</label>
            <input v-model="form.description" class="input" />
          </div>
          <div class="field">
            <label class="field__label">{{ t("apps.redirectUris") }}</label>
            <textarea v-model="form.redirects" class="input" />
            <span class="field__hint">{{ t("apps.redirectHint") }}</span>
          </div>
          <div class="field">
            <label class="field__label">{{ t("apps.scopes") }}</label>
            <input v-model="form.scopes" class="input" />
          </div>
          <q-toggle v-model="form.isPublic" :label="t('apps.publicClient')" dense />
        </div>
        <div class="card__foot">
          <button class="btn btn--ghost" @click="createDialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busy" @click="create">{{ t("common.create") }}</button>
        </div>
      </q-card>
    </q-dialog>

    <q-dialog v-model="editDialog">
      <q-card v-if="editing" class="dialog--wide">
        <div class="card__head">
          <div class="grow">
            <div class="card__title">{{ editing.name }}</div>
            <div class="card__desc">{{ t("apps.editHint") }}</div>
          </div>
          <span class="chip" :class="editing.status === 0 ? 'chip--success' : ''">
            <span class="chip__dot" />{{ t(editing.status === 0 ? "apps.active" : "apps.disabled") }}
          </span>
        </div>
        <div class="card__body form">
          <section class="edit-section">
            <h3 class="edit-section__title">{{ t("apps.sectionBasic") }}</h3>
            <div class="edit-logo">
              <div class="edit-logo__preview">
                <img v-if="editing.logo" :src="logoUrl" alt="" />
                <q-icon v-else name="image" size="22px" />
              </div>
              <div class="edit-logo__actions">
                <div class="cluster">
                  <button class="btn btn--secondary" @click="logoInput?.click()">{{ t("apps.uploadLogo") }}</button>
                  <button v-if="editing.logo" class="btn btn--ghost" @click="removeLogo">{{ t("common.remove") }}</button>
                </div>
                <span class="field__hint">{{ t("apps.logoHint") }}</span>
              </div>
              <input ref="logoInput" type="file" accept="image/png,image/jpeg,image/webp" hidden @change="onLogo" />
            </div>
            <div v-if="ownerOptions.length > 1" class="field">
              <label class="field__label">{{ t("apps.owner") }}</label>
              <q-select
                v-model="editForm.groupId"
                :options="ownerOptions"
                option-value="value"
                option-label="label"
                emit-value
                map-options
                dense
                outlined
              />
              <span class="field__hint">{{ t("apps.ownerHint") }}</span>
            </div>
            <div class="field__grid">
              <div class="field">
                <label class="field__label">{{ t("common.name") }}</label>
                <input v-model="editForm.name" class="input" />
              </div>
              <div class="field">
                <label class="field__label">{{ t("common.description") }}</label>
                <input v-model="editForm.description" class="input" />
              </div>
            </div>
          </section>

          <section class="edit-section">
            <h3 class="edit-section__title">{{ t("apps.sectionOauth") }}</h3>
            <div class="field">
              <label class="field__label">{{ t("apps.clientId") }}</label>
              <div class="copy-row">
                <code class="mono">{{ editing.client_id }}</code>
                <button class="btn btn--ghost" @click="copy(editing.client_id)">
                  <q-icon name="content_copy" size="16px" />{{ t("common.copy") }}
                </button>
              </div>
            </div>
            <div class="field">
              <label class="field__label">{{ t("apps.redirectUris") }}</label>
              <div v-for="(uri, index) in editForm.redirectUris" :key="`uri-${index}`" class="list-row">
                <input v-model="editForm.redirectUris[index]" class="input grow" placeholder="https://example.com/callback" />
                <button class="btn btn--ghost" :aria-label="t('common.delete')" @click="editForm.redirectUris.splice(index, 1)">
                  <q-icon name="delete" size="18px" />
                </button>
              </div>
              <button class="btn btn--ghost btn--sm" @click="editForm.redirectUris.push('')">
                <q-icon name="add" size="18px" />{{ t("apps.addRedirect") }}
              </button>
              <span class="field__hint">{{ t("apps.redirectHint") }}</span>
            </div>
            <div class="field">
              <label class="field__label">{{ t("apps.grantTypes") }}</label>
              <div class="chip-select">
                <button
                  v-for="option in grantOptions"
                  :key="option"
                  type="button"
                  class="chip chip--toggle"
                  :class="editForm.grantTypes.includes(option) ? 'chip--brand' : ''"
                  @click="toggleGrant(option)"
                >{{ option }}</button>
              </div>
            </div>
            <div class="field">
              <label class="field__label">{{ t("apps.scopes") }}</label>
              <input v-model="editForm.scopes" class="input" placeholder="openid profile email" />
              <div class="chip-select">
                <button
                  v-for="option in scopeOptions"
                  :key="option"
                  type="button"
                  class="chip chip--toggle"
                  @click="addScope(option)"
                >+ {{ option }}</button>
              </div>
            </div>
            <div class="setting-row">
              <div>
                <div>{{ t("apps.publicClient") }}</div>
                <div class="field__hint">{{ t("apps.publicHint") }}</div>
              </div>
              <q-toggle v-model="editForm.isPublic" dense />
            </div>
          </section>

          <section class="edit-section">
            <h3 class="edit-section__title">{{ t("apps.sectionTokens") }}</h3>
            <div class="field__grid">
              <div class="field">
                <label class="field__label">{{ t("apps.accessTtl") }}</label>
                <input v-model.number="editForm.accessTtl" class="input" type="number" min="60" max="86400" />
                <span class="field__hint">{{ t("apps.ttlHint") }}</span>
              </div>
              <div class="field">
                <label class="field__label">{{ t("apps.refreshTtl") }}</label>
                <input v-model.number="editForm.refreshTtl" class="input" type="number" min="300" max="2592000" />
                <span class="field__hint">{{ t("apps.ttlHint") }}</span>
              </div>
            </div>
            <div class="setting-row">
              <div>
                <div>{{ t("apps.active") }}</div>
                <div class="field__hint">{{ t("apps.activeHint") }}</div>
              </div>
              <q-toggle v-model="editForm.enabled" dense />
            </div>
          </section>

          <section class="edit-section edit-section--danger">
            <h3 class="edit-section__title">{{ t("apps.sectionDanger") }}</h3>
            <div class="setting-row">
              <div>
                <div>{{ t("apps.rotateSecret") }}</div>
                <div class="field__hint">{{ t("apps.rotateSecretHint") }}</div>
              </div>
              <button class="btn btn--secondary" :disabled="editing.is_public" @click="rotateSecret">{{ t("apps.rotateSecretAction") }}</button>
            </div>
            <div class="setting-row">
              <div>
                <div>{{ t("apps.deleteApp") }}</div>
                <div class="field__hint">{{ t("apps.deleteAppHint") }}</div>
              </div>
              <button class="btn btn--danger" @click="removeApp">{{ t("common.delete") }}</button>
            </div>
          </section>
        </div>
        <div class="card__foot">
          <button class="btn btn--ghost" @click="editDialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busy" @click="save">{{ t("common.save") }}</button>
        </div>
      </q-card>
    </q-dialog>

    <q-dialog v-model="moveDialog">
      <q-card class="dialog">
        <div class="card__head">
          <div class="grow">
            <div class="card__title">{{ t("apps.moveTitle") }}</div>
            <div class="card__desc">{{ movingApp?.name }}</div>
          </div>
        </div>
        <div class="card__body form">
          <div class="field">
            <label class="field__label">{{ t("apps.owner") }}</label>
            <q-select
              v-model="moveTarget"
              :options="moveTargets"
              option-value="value"
              option-label="label"
              emit-value
              map-options
              dense
              outlined
            />
            <span class="field__hint">{{ t("apps.moveHint") }}</span>
          </div>
        </div>
        <div class="card__foot">
          <button class="btn btn--ghost" @click="moveDialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="moving || !moveTarget" @click="confirmMove">{{ t("apps.moveConfirm") }}</button>
        </div>
      </q-card>
    </q-dialog>

    <q-dialog v-model="secretDialog">
      <q-card class="dialog--wide">
        <div class="card__head">
          <div class="grow">
            <div class="card__title">{{ t("apps.secretOnce") }}</div>
            <div class="card__desc">{{ t("apps.secretWarning") }}</div>
          </div>
        </div>
        <div class="card__body form">
          <div class="field">
            <label class="field__label">{{ t("apps.clientId") }}</label>
            <div class="cluster">
              <input class="input grow" :value="secret.client_id" readonly />
              <button class="btn btn--secondary" @click="copy(secret.client_id)"><q-icon name="content_copy" size="16px" /></button>
            </div>
          </div>
          <div class="field">
            <label class="field__label">Client Secret</label>
            <div class="cluster">
              <input class="input grow" :value="secret.client_secret" readonly />
              <button class="btn btn--secondary" @click="copy(secret.client_secret)"><q-icon name="content_copy" size="16px" /></button>
            </div>
          </div>
        </div>
        <div class="card__foot">
          <button class="btn btn--primary" @click="secretDialog = false">{{ t("common.confirm") }}</button>
        </div>
      </q-card>
    </q-dialog>

    <q-dialog v-model="grantsDialog">
      <q-card class="dialog">
        <div class="card__head">
          <div class="grow"><div class="card__title">{{ t("apps.grants") }}</div></div>
        </div>
        <div class="card__body">
          <EmptyState v-if="!grants.length" :title="t('apps.noGrants')" />
          <div v-else class="rows">
            <div v-for="grant in grants" :key="grant.user.uid" class="row">
              <div class="row__avatar">{{ (grant.user.display_name || grant.user.username).slice(0, 1).toUpperCase() }}</div>
              <div class="row__main">
                <div class="row__title">{{ grant.user.display_name }}</div>
                <div class="row__meta">@{{ grant.user.username }} · {{ grant.scopes.join(" ") }}</div>
              </div>
            </div>
          </div>
        </div>
      </q-card>
    </q-dialog>
  </AppPage>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { Dialog, Notify, copyToClipboard } from "quasar";
import { del, get, patch, post, put, upload } from "../api";
import { selectGroup, session } from "../auth";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import EmptyState from "../components/EmptyState.vue";
import OrgHeader from "../components/OrgHeader.vue";
import { showError } from "../errors";

interface AppItem {
  aid: string;
  client_id: string;
  name: string;
  description?: string | null;
  redirect_uris: string[];
  grant_types: string[];
  scopes: string[];
  status: number;
  is_public: boolean;
  has_secret: boolean;
  access_token_ttl: number;
  refresh_token_ttl: number;
  logo?: string | null;
  owner: { type: string; id: string | null; name: string; slug?: string | null };
}

const route = useRoute();
const router = useRouter();
const gid = computed(() => (route.params.gid as string) || "");
const apps = ref<AppItem[]>([]);
const loading = ref(false);
const busy = ref(false);
const createDialog = ref(false);
const editDialog = ref(false);
const secretDialog = ref(false);
const moveDialog = ref(false);
const movingApp = ref<AppItem | null>(null);
const moveTarget = ref("");
const moving = ref(false);
const grantsDialog = ref(false);
const editing = ref<AppItem | null>(null);
const grants = ref<Array<{ user: { uid: string; username: string; display_name: string }; scopes: string[] }>>([]);
const secret = reactive({ client_id: "", client_secret: "" });
const form = reactive({ name: "", description: "", redirects: "", scopes: "openid profile email", isPublic: false });
const grantOptions = ["authorization_code", "refresh_token"];
const scopeOptions = ["openid", "profile", "email", "phone", "offline_access"];
const editForm = reactive({
  name: "",
  description: "",
  redirectUris: [""] as string[],
  grantTypes: ["authorization_code"] as string[],
  scopes: "",
  isPublic: false,
  accessTtl: 900,
  refreshTtl: 2592000,
  enabled: true,
  groupId: "0",
});
const logoInput = ref<HTMLInputElement | null>(null);
const logoVersion = ref(Date.now());
const logoUrl = computed(() => (editing.value?.logo ? `${editing.value.logo}?v=${logoVersion.value}` : ""));

async function load() {
  loading.value = true;
  try {
    if (gid.value) {
      apps.value = (await get<{ items: AppItem[] }>(`/v2/groups/${gid.value}/apps`)).items;
    } else {
      apps.value = (await get<{ items: AppItem[] }>("/v2/apps")).items;
    }
  } catch (error) {
    showError(error);
  } finally {
    loading.value = false;
  }
}

function lines(value: string): string[] {
  return value.split("\n").map((item) => item.trim()).filter(Boolean);
}

function openCreate() {
  form.name = "";
  form.description = "";
  form.redirects = "http://localhost:3000/callback";
  form.scopes = "openid profile email";
  form.isPublic = false;
  createDialog.value = true;
}

async function create() {
  busy.value = true;
  try {
    const payload = {
      name: form.name.trim(),
      description: form.description.trim() || null,
      redirect_uris: lines(form.redirects),
      scopes: form.scopes.split(/\s+/).filter(Boolean),
      grant_types: ["authorization_code", "refresh_token"],
      is_public: form.isPublic,
    };
    const created = gid.value
      ? await post<AppItem & { client_secret?: string }>(`/v2/groups/${gid.value}/apps`, payload)
      : await post<AppItem & { client_secret?: string }>("/v2/apps", payload);
    createDialog.value = false;
    secret.client_id = created.client_id;
    secret.client_secret = created.client_secret ?? "";
    secretDialog.value = true;
    await load();
  } catch (error) {
    showError(error);
  } finally {
    busy.value = false;
  }
}

const ownerOptions = computed(() => {
  const groups = (session.user?.groups ?? []).filter((group) => group.role === "owner");
  return [
    { value: "0", label: t("apps.ownerPersonal") },
    ...groups.map((group) => ({ value: String(group.gid ?? ""), label: group.name })),
  ];
});

function currentOwnerGroup(app: AppItem): string {
  return app.owner.type === "group" && app.owner.id ? String(app.owner.id) : "0";
}

const moveTargets = computed(() => {
  const current = movingApp.value ? currentOwnerGroup(movingApp.value) : null;
  return ownerOptions.value.filter((option) => option.value !== current);
});

function openMove(app: AppItem) {
  movingApp.value = app;
  const first = moveTargets.value.find((option) => option.value !== "0") ?? moveTargets.value[0];
  moveTarget.value = first?.value ?? "";
  moveDialog.value = true;
}

async function confirmMove() {
  if (!movingApp.value || !moveTarget.value) return;
  moving.value = true;
  try {
    const target = moveTarget.value;
    await patch(`/v2/apps/${movingApp.value.aid}`, { group_id: target });
    moveDialog.value = false;
    Notify.create({ type: "positive", message: t("msg.saved") });
    router.push(target === "0" ? "/apps" : `/organizations/${target}/apps`);
  } catch (error) {
    showError(error);
  } finally {
    moving.value = false;
  }
}

function openEdit(app: AppItem) {
  editing.value = app;
  editForm.name = app.name;
  editForm.description = app.description ?? "";
  editForm.redirectUris = app.redirect_uris.length ? [...app.redirect_uris] : [""];
  editForm.grantTypes = app.grant_types.length ? [...app.grant_types] : ["authorization_code"];
  editForm.scopes = app.scopes.join(" ");
  editForm.isPublic = app.is_public;
  editForm.accessTtl = app.access_token_ttl;
  editForm.refreshTtl = app.refresh_token_ttl;
  editForm.enabled = app.status === 0;
  editForm.groupId = currentOwnerGroup(app);
  editDialog.value = true;
}

function toggleGrant(option: string) {
  const index = editForm.grantTypes.indexOf(option);
  if (index >= 0) {
    if (editForm.grantTypes.length === 1) return;
    editForm.grantTypes.splice(index, 1);
  } else {
    editForm.grantTypes.push(option);
  }
}

function addScope(option: string) {
  const scopes = new Set(editForm.scopes.split(/\s+/).filter(Boolean));
  scopes.add(option);
  editForm.scopes = [...scopes].join(" ");
}

async function removeLogo() {
  if (!editing.value) return;
  try {
    await del(`/v2/apps/${editing.value.aid}/logo`);
    await load();
    const refreshed = apps.value.find((app) => app.aid === editing.value?.aid);
    if (refreshed) editing.value = refreshed;
    logoVersion.value = Date.now();
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    showError(error);
  }
}

async function rotateSecret() {
  if (!editing.value) return;
  try {
    const rotated = await put<{ client_id: string; client_secret?: string }>(`/v2/apps/${editing.value.aid}/secret`);
    secret.client_id = rotated.client_id ?? editing.value.client_id;
    secret.client_secret = rotated.client_secret ?? "";
    secretDialog.value = true;
    await load();
  } catch (error) {
    showError(error);
  }
}

async function removeApp() {
  if (!editing.value) return;
  const target = editing.value;
  Dialog.create({
    title: t("apps.deleteApp"),
    message: t("apps.deleteAppConfirm", { name: target.name }),
    cancel: true,
    persistent: true,
  }).onOk(async () => {
    try {
      await del(`/v2/apps/${target.aid}`);
      editDialog.value = false;
      Notify.create({ type: "positive", message: t("msg.deleted") });
      await load();
    } catch (error) {
      showError(error);
    }
  });
}

async function save() {
  if (!editing.value) return;
  busy.value = true;
  try {
    const before = editing.value;
    const payload: Record<string, unknown> = {
      name: editForm.name.trim(),
      description: editForm.description.trim(),
      redirect_uris: editForm.redirectUris.map((uri) => uri.trim()).filter(Boolean),
      grant_types: editForm.grantTypes,
      scopes: editForm.scopes.split(/\s+/).filter(Boolean),
      status: editForm.enabled ? "active" : "disabled",
      is_public: editForm.isPublic,
      access_token_ttl: Number(editForm.accessTtl),
      refresh_token_ttl: Number(editForm.refreshTtl),
    };
    const transferred = editForm.groupId !== currentOwnerGroup(before);
    if (transferred) payload.group_id = editForm.groupId;
    await patch(`/v2/apps/${before.aid}`, payload);
    editDialog.value = false;
    Notify.create({ type: "positive", message: t("msg.saved") });
    if (transferred) {
      router.push(editForm.groupId === "0" ? "/apps" : `/organizations/${editForm.groupId}/apps`);
      return;
    }
    await load();
  } catch (error) {
    showError(error);
  } finally {
    busy.value = false;
  }
}

async function onLogo(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file || !editing.value) return;
  try {
    await upload(`/v2/apps/${editing.value.aid}/logo`, file);
    await load();
    const refreshed = apps.value.find((app) => app.aid === editing.value?.aid);
    if (refreshed) editing.value = refreshed;
    logoVersion.value = Date.now();
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    showError(error);
  }
}

function rotate(app: AppItem) {
  Dialog.create({ title: t("apps.rotateSecret"), message: t("apps.rotateConfirm"), cancel: true, ok: t("common.confirm") }).onOk(async () => {
    try {
      const result = await put<{ client_id: string; client_secret: string }>(`/v2/apps/${app.aid}/secret`);
      secret.client_id = result.client_id;
      secret.client_secret = result.client_secret;
      secretDialog.value = true;
    } catch (error) {
      showError(error);
    }
  });
}

function remove(app: AppItem) {
  Dialog.create({ title: t("common.delete"), message: t("apps.deleteConfirm"), cancel: true, ok: t("common.delete") }).onOk(async () => {
    try {
      await del(`/v2/apps/${app.aid}`);
      Notify.create({ type: "positive", message: t("msg.deleted") });
      await load();
    } catch (error) {
      showError(error);
    }
  });
}

async function openGrants(app: AppItem) {
  try {
    grants.value = (await get<{ items: typeof grants.value }>(`/v2/apps/${app.aid}/grants`)).items;
    grantsDialog.value = true;
  } catch (error) {
    showError(error);
  }
}

function copy(value: string) {
  copyToClipboard(value).then(() => Notify.create({ type: "positive", message: t("common.copied") }));
}

onMounted(() => {
  if (gid.value) {
    const group = session.user?.groups?.find((item) => item.gid === gid.value);
    if (group && session.currentGroup?.gid !== gid.value) selectGroup(group);
  }
  load();
});
</script>