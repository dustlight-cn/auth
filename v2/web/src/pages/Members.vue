<template>
  <div>
    <OrgHeader :gid="gid" tab="members">
      <template #actions>
        <button v-if="canManage" class="btn btn--primary" @click="dialog = true">
          <q-icon name="person_add" size="18px" />{{ t("members.add") }}
        </button>
      </template>
    </OrgHeader>

    <div v-if="!canManage" class="notice notice--info q-mb-md">{{ t("members.ownerOnly") }}</div>

    <div class="card">
      <div v-if="loading" class="q-pa-lg row justify-center"><q-spinner color="primary" size="26px" /></div>
      <div v-else-if="!members.length" class="empty">
        <div class="empty__icon"><q-icon name="group" size="26px" /></div>
        <div class="empty__title">{{ t("members.emptyTitle") }}</div>
        <div class="empty__text">{{ t("members.emptyText") }}</div>
      </div>
      <div v-else class="rows">
        <div v-for="member in members" :key="member.uid" class="row">
          <div class="row__avatar">
            <img v-if="member.avatar" :src="member.avatar" />
            <span v-else>{{ (member.display_name || member.username).slice(0, 1).toUpperCase() }}</span>
          </div>
          <div class="row__main">
            <div class="row__title">
              {{ member.display_name }}
              <span v-if="member.uid === session.user?.uid" class="chip chip--brand" style="margin-left: 6px">{{ t("members.you") }}</span>
            </div>
            <div class="row__meta">@{{ member.username }}</div>
          </div>
          <div class="row__side">
            <select v-if="canManage" class="input" style="width: 132px; height: 34px" :value="member.role" @change="changeRole(member, ($event.target as HTMLSelectElement).value)">
              <option value="owner">{{ t("members.roleOwner") }}</option>
              <option value="member">{{ t("members.roleMember") }}</option>
            </select>
            <span v-else class="chip" :class="member.role === 'owner' ? 'chip--brand' : ''">{{ roleLabel(member.role) }}</span>
            <q-btn v-if="canManage" flat dense round icon="person_remove" size="sm" @click="remove(member)" />
          </div>
        </div>
      </div>
    </div>

    <q-dialog v-model="dialog">
      <q-card style="width: 420px; max-width: 94vw">
        <div class="card__head" style="border: 0"><div><div class="card__title">{{ t("members.add") }}</div><div class="card__desc">{{ t("members.addHint") }}</div></div></div>
        <q-card-section class="q-gutter-md" style="padding: 20px">
          <div class="field"><div class="field__label">{{ t("members.username") }}</div><input v-model="username" class="input" placeholder="alice" /></div>
          <div class="field"><div class="field__label">{{ t("members.role") }}</div>
            <select v-model="role" class="input">
              <option value="member">{{ t("members.roleMember") }}</option>
              <option value="owner">{{ t("members.roleOwner") }}</option>
            </select>
          </div>
        </q-card-section>
        <q-card-actions style="padding: 12px 20px 18px" align="right">
          <button class="btn btn--secondary" @click="dialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busy" @click="add">{{ t("members.add") }}</button>
        </q-card-actions>
      </q-card>
    </q-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { Dialog, Notify } from "quasar";
import { del, get, put } from "../api";
import { useRoute } from "vue-router";
import { selectGroup, session } from "../auth";
import OrgHeader from "../components/OrgHeader.vue";
import { t } from "../i18n";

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
const loading = ref(false);
const busy = ref(false);
const dialog = ref(false);
const username = ref("");
const role = ref("member");
const canManage = computed(() => session.currentGroup?.role === "owner" || session.user?.is_platform_admin === true);

function roleLabel(role?: string) {
  return role === "owner" ? t("members.roleOwner") : t("members.roleMember");
}

async function load() {
  if (!gid.value) return;
  loading.value = true;
  try {
    members.value = await get<Member[]>(`/v2/groups/${gid.value}/members`);
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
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
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busy.value = false;
  }
}

async function changeRole(member: Member, value: string) {
  try {
    await put(`/v2/groups/${gid.value}/members/${member.uid}`, { role: value });
    await load();
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

function remove(member: Member) {
  Dialog.create({ title: t("members.removeConfirm"), message: `@${member.username}`, cancel: true, ok: t("common.delete") }).onOk(async () => {
    try {
      await del(`/v2/groups/${gid.value}/members/${member.uid}`);
      await load();
    } catch (error) {
      Notify.create({ type: "negative", message: (error as Error).message });
    }
  });
}

onMounted(() => {
  const group = session.user?.groups?.find((g) => g.gid === gid.value);
  if (group && session.currentGroup?.gid !== gid.value) selectGroup(group);
  load();
});
</script>