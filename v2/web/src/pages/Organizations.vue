<template>
  <div>
    <div style="padding: 8px 0 8px; display: flex; align-items: center">
      <div style="flex: 1">
        <div style="font-size: 28px; font-weight: 400">{{ t("org.title") }}</div>
        <div style="font-size: 14px; color: var(--ink-2); margin-top: 6px">{{ t("org.subtitle") }}</div>
      </div>
      <button class="btn btn--primary" @click="dialog = true"><q-icon name="add" size="18px" />{{ t("org.create") }}</button>
    </div>

    <div class="g-card" style="margin-top: 16px">
      <div class="g-card__body" style="padding-top: 12px; padding-bottom: 12px">
        <div v-if="!groups.length" class="empty">
          <div class="empty__icon"><q-icon name="workspaces" size="28px" /></div>
          <div class="empty__title">{{ t("home.noGroups") }}</div>
          <div class="empty__text">{{ t("home.noGroupsHint") }}</div>
          <div class="empty__action"><button class="btn btn--primary" @click="dialog = true">{{ t("org.create") }}</button></div>
        </div>
        <div v-for="group in groups" :key="group.gid" class="org-item" @click="open(group)">
          <div class="org-item__logo">{{ (group.name || "?").slice(0, 1).toUpperCase() }}</div>
          <div class="row__main">
            <div class="row__title">{{ group.name }}
              <span class="chip" :class="group.role === 'owner' ? 'chip--brand' : ''" style="margin-left: 8px">
                {{ group.role === "owner" ? t("home.roleOwner") : t("home.roleMember") }}
              </span>
            </div>
            <div class="row__meta">{{ group.slug }} · {{ group.member_count ?? "—" }} {{ t("home.members") }} · {{ group.app_count ?? "—" }} {{ t("home.apps") }}</div>
          </div>
          <div class="row__side">
            <span class="btn btn--secondary">{{ t("org.open") }}</span>
          </div>
        </div>
      </div>
    </div>

    <div class="g-card">
      <div class="g-card__head">
        <div class="g-card__title">{{ t("org.personalTitle") }}</div>
        <div class="g-card__desc">{{ t("home.personalHint") }}</div>
      </div>
      <div class="g-card__body" style="padding-top: 4px">
        <div class="g-row g-row--link" @click="router.push('/apps?owner=me')">
          <div class="g-row__icon"><q-icon name="person" size="20px" /></div>
          <div class="g-row__main"><div class="g-row__label">{{ t("apps.personalTab") }}</div></div>
          <div class="g-row__side"><q-icon name="chevron_right" size="20px" /></div>
        </div>
      </div>
    </div>

    <q-dialog v-model="dialog">
      <q-card style="width: 460px; max-width: 94vw">
        <div class="g-card__head"><div class="g-card__title">{{ t("group.new") }}</div><div class="g-card__desc">{{ t("group.newHint") }}</div></div>
        <q-card-section class="q-gutter-md" style="padding: 16px 24px">
          <div class="field"><div class="field__label">{{ t("group.name") }}</div><input v-model="form.name" class="input" :placeholder="t('group.namePlaceholder')" /></div>
          <div class="field"><div class="field__label">{{ t("group.slug") }}</div><input v-model="form.slug" class="input" placeholder="my-team" /><div class="field__hint">{{ t("group.slugHint") }}</div></div>
          <div class="field"><div class="field__label">{{ t("group.description") }}</div><input v-model="form.description" class="input" /></div>
        </q-card-section>
        <q-card-actions style="padding: 8px 24px 20px" align="right">
          <button class="btn btn--ghost" @click="dialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busy" @click="create">{{ t("common.create") }}</button>
        </q-card-actions>
      </q-card>
    </q-dialog>
  </div>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from "vue";
import { useRouter } from "vue-router";
import { Notify } from "quasar";
import { get, post } from "../api";
import { refreshMe, selectGroup, session, type GroupRef } from "../auth";
import { t } from "../i18n";

interface GroupCard extends GroupRef {
  member_count?: number;
  app_count?: number;
}

const router = useRouter();
const groups = ref<GroupCard[]>([]);
const dialog = ref(false);
const busy = ref(false);
const form = reactive({ name: "", slug: "", description: "" });

function open(group: GroupRef) {
  selectGroup(group);
  router.push(`/organizations/${group.gid}/apps`);
}

async function create() {
  busy.value = true;
  try {
    const group = await post<GroupRef>("/v2/groups", {
      slug: form.slug.trim(),
      name: form.name.trim(),
      description: form.description.trim() || null,
      is_public: false,
    });
    await refreshMe();
    const created = session.user?.groups?.find((g) => g.gid === group.gid) ?? null;
    if (created) selectGroup(created);
    dialog.value = false;
    form.name = "";
    form.slug = "";
    form.description = "";
    router.push(`/organizations/${group.gid}/apps`);
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busy.value = false;
  }
}

onMounted(async () => {
  groups.value = (session.user?.groups ?? []) as GroupCard[];
  try {
    const detailed = await get<{ items: GroupCard[] }>("/v2/me/groups");
    groups.value = detailed.items;
  } catch {
    // keep the session copy
  }
});
</script>