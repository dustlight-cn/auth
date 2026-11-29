<template>
  <AppPage>
    <OrgHeader :gid="gid" tab="members">
      <template #actions>
        <div v-if="members.length > 5" class="search">
          <q-icon name="search" size="18px" />
          <input v-model="query" class="search__input" :placeholder="t('members.search')" />
        </div>
        <button v-if="canManage" class="btn btn--primary" @click="dialog = true">
          <q-icon name="person_add" size="18px" />{{ t("members.add") }}
        </button>
      </template>
    </OrgHeader>

    <div v-if="!canManage" class="notice notice--info">{{ t("members.ownerOnly") }}</div>

    <SectionCard>
      <div v-if="loading" class="row justify-center q-pa-lg"><q-spinner color="primary" size="26px" /></div>
      <EmptyState v-else-if="!members.length" icon="group" :title="t('members.emptyTitle')" :text="t('members.emptyText')" />
      <EmptyState v-else-if="!filtered.length" icon="search_off" :title="t('members.noMatch')" :text="t('members.noMatchHint')" />
      <div v-else class="rows">
        <div v-for="member in filtered" :key="member.uid" class="row">
          <div class="row__avatar">
            <img v-if="member.avatar" :src="member.avatar" alt="" />
            <span v-else>{{ (member.display_name || member.username).slice(0, 1).toUpperCase() }}</span>
          </div>
          <div class="row__main">
            <div class="row__title">
              {{ member.display_name }}
              <span v-if="member.uid === session.user?.uid" class="chip chip--brand">{{ t("members.you") }}</span>
            </div>
            <div class="row__meta">@{{ member.username }}</div>
          </div>
          <div class="row__side">
            <q-btn
              v-if="canManage && member.uid !== session.user?.uid"
              flat
              dense
              no-caps
              class="chip chip--menu"
              :class="member.role === 'owner' ? 'chip--brand' : ''"
            >
              {{ roleLabel(member.role) }}
              <q-icon name="expand_more" size="16px" />
              <q-menu anchor="bottom right" self="top right">
                <q-list class="menu">
                  <q-item clickable :disable="member.role === 'owner'" @click="changeRole(member, 'owner')">
                    <q-item-section>{{ t("members.roleOwner") }}</q-item-section>
                  </q-item>
                  <q-item clickable :disable="member.role === 'member'" @click="changeRole(member, 'member')">
                    <q-item-section>{{ t("members.roleMember") }}</q-item-section>
                  </q-item>
                </q-list>
              </q-menu>
            </q-btn>
            <span v-else class="chip" :class="member.role === 'owner' ? 'chip--brand' : ''">{{ roleLabel(member.role) }}</span>
            <q-btn
              v-if="canManage && member.uid !== session.user?.uid"
              flat
              dense
              round
              icon="person_remove"
              size="sm"
              @click="remove(member)"
            />
          </div>
        </div>
      </div>
    </SectionCard>

    <q-dialog v-model="dialog">
      <q-card class="dialog--sm">
        <div class="card__head">
          <div class="grow">
            <div class="card__title">{{ t("members.add") }}</div>
            <div class="card__desc">{{ t("members.addHint") }}</div>
          </div>
        </div>
        <div class="card__body form">
          <div class="field">
            <label class="field__label">{{ t("members.username") }}</label>
            <input v-model="username" class="input" placeholder="alice" />
          </div>
          <div class="field">
            <label class="field__label">{{ t("members.role") }}</label>
            <select v-model="role" class="input">
              <option value="member">{{ t("members.roleMember") }}</option>
              <option value="owner">{{ t("members.roleOwner") }}</option>
            </select>
          </div>
        </div>
        <div class="card__foot">
          <button class="btn btn--ghost" @click="dialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busy" @click="add">{{ t("members.add") }}</button>
        </div>
      </q-card>
    </q-dialog>
  </AppPage>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRoute } from "vue-router";
import { Dialog, Notify } from "quasar";
import { del, get, put } from "../api";
import { selectGroup, session } from "../auth";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import EmptyState from "../components/EmptyState.vue";
import OrgHeader from "../components/OrgHeader.vue";
import { showError } from "../errors";

interface Member {
  uid: string;
  username: string;
  display_name: string;
  avatar?: string | null;
  role: "owner" | "member";
}

const route = useRoute();
const gid = computed(() => String(route.params.gid));
const members = ref<Member[]>([]);
const query = ref("");
const loading = ref(false);
const busy = ref(false);
const dialog = ref(false);
const username = ref("");
const role = ref("member");
const filtered = computed(() => {
  const needle = query.value.trim().toLowerCase();
  if (!needle) return members.value;
  return members.value.filter(
    (member) =>
      member.username.toLowerCase().includes(needle) ||
      (member.display_name || "").toLowerCase().includes(needle),
  );
});

const canManage = computed(() => session.currentGroup?.role === "owner" || session.user?.is_platform_admin === true);

function roleLabel(value?: string) {
  return value === "owner" ? t("members.roleOwner") : t("members.roleMember");
}

async function load() {
  loading.value = true;
  try {
    members.value = await get<Member[]>(`/v2/groups/${gid.value}/members`);
  } catch (error) {
    showError(error);
  } finally {
    loading.value = false;
  }
}

async function add() {
  if (!username.value.trim()) return;
  busy.value = true;
  try {
    await put(`/v2/groups/${gid.value}/members/0`, { username: username.value.trim(), role: role.value });
    dialog.value = false;
    username.value = "";
    await load();
  } catch (error) {
    showError(error);
  } finally {
    busy.value = false;
  }
}

async function changeRole(member: Member, value: string) {
  try {
    await put(`/v2/groups/${gid.value}/members/${member.uid}`, { role: value });
    await load();
  } catch (error) {
    showError(error);
  }
}

function remove(member: Member) {
  Dialog.create({ title: t("members.removeConfirm"), message: `@${member.username}`, cancel: true, ok: t("common.delete") }).onOk(async () => {
    try {
      await del(`/v2/groups/${gid.value}/members/${member.uid}`);
      await load();
    } catch (error) {
      showError(error);
    }
  });
}

onMounted(() => {
  const group = session.user?.groups?.find((item) => item.gid === gid.value);
  if (group && session.currentGroup?.gid !== gid.value) selectGroup(group);
  load();
});
</script>