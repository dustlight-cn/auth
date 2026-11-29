<template>
  <AppPage :title="t('org.title')" :subtitle="t('org.subtitle')">
    <template #actions>
      <button class="btn btn--primary" @click="dialog = true">
        <q-icon name="add" size="18px" />{{ t("org.create") }}
      </button>
    </template>

    <SectionCard>
      <EmptyState v-if="!groups.length" icon="workspaces" :title="t('home.noGroups')" :text="t('home.noGroupsHint')">
        <template #action>
          <button class="btn btn--primary" @click="dialog = true">{{ t("org.create") }}</button>
        </template>
      </EmptyState>
      <div v-else class="rows">
        <button v-for="group in groups" :key="group.gid" type="button" class="info-row info-row--link" @click="open(group)">
          <span class="org-item__logo">
            <img v-if="group.logo" :src="group.logo" :alt="group.name" />
            <template v-else>{{ (group.name || "?").slice(0, 1).toUpperCase() }}</template>
          </span>
          <span class="info-row__main">
            <span class="info-row__label">
              {{ group.name }}
              <span class="chip" :class="group.role === 'owner' ? 'chip--brand' : ''">
                {{ group.role === "owner" ? t("home.roleOwner") : t("home.roleMember") }}
              </span>
            </span>
            <span class="info-row__value">
              {{ group.member_count ?? "—" }} {{ t("home.members") }} · {{ group.app_count ?? "—" }} {{ t("home.apps") }}
            </span>
          </span>
          <span class="info-row__side">
            {{ t("org.open") }}<q-icon name="chevron_right" size="20px" />
          </span>
        </button>
      </div>
    </SectionCard>

    <SectionCard :title="t('org.personalTitle')" :description="t('home.personalHint')">
      <InfoRow clickable icon="person" :label="t('apps.personalTab')" @click="router.push('/apps')" />
    </SectionCard>

    <q-dialog v-model="dialog">
      <q-card class="dialog">
        <div class="card__head">
          <div class="grow">
            <div class="card__title">{{ t("group.new") }}</div>
            <div class="card__desc">{{ t("group.newHint") }}</div>
          </div>
        </div>
        <div class="card__body form">
          <div class="field">
            <label class="field__label">{{ t("group.name") }}</label>
            <input v-model="form.name" class="input" :placeholder="t('group.namePlaceholder')" />
          </div>
          <div class="field">
            <label class="field__label">{{ t("group.slug") }}</label>
            <input v-model="form.slug" class="input" placeholder="my-team" />
            <span class="field__hint">{{ t("group.slugHint") }}</span>
          </div>
          <div class="field">
            <label class="field__label">{{ t("group.description") }}</label>
            <input v-model="form.description" class="input" />
          </div>
        </div>
        <div class="card__foot">
          <button class="btn btn--ghost" @click="dialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busy" @click="create">{{ t("common.create") }}</button>
        </div>
      </q-card>
    </q-dialog>
  </AppPage>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from "vue";
import { useRouter } from "vue-router";
import { Notify } from "quasar";
import { get, post } from "../api";
import { refreshMe, selectGroup, session, type GroupRef } from "../auth";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import InfoRow from "../components/InfoRow.vue";
import EmptyState from "../components/EmptyState.vue";
import { showError } from "../errors";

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
    const created = session.user?.groups?.find((item) => item.gid === group.gid) ?? null;
    if (created) selectGroup(created);
    dialog.value = false;
    form.name = "";
    form.slug = "";
    form.description = "";
    router.push(`/organizations/${group.gid}/apps`);
  } catch (error) {
    showError(error);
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