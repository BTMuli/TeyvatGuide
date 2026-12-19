<template>
  <div class="cp-user" @click="handleOpenProfile">
    <CpAvatar :size="48" :user="relation.user" />
    <div class="cp-user-content">
      <div class="cp-user-heading">
        <TUserFollow
          v-if="action || following || relation.is_followed"
          :following
          :followed="action === 'follow-back' || relation.is_followed"
          :size="20"
          :readonly="!action"
          :disabled="actionDisabled"
          :loading="actionLoading"
          @toggle="handleAction"
        />
        <button
          :aria-label="`查看 ${relation.user.nickname || '用户'} 的米游社主页`"
          :title="relation.user.nickname"
          class="cp-user-name"
          type="button"
          @click.stop="handleOpenProfile"
        >
          {{ relation.user.nickname }}
        </button>
        <span class="cp-user-id">ID: {{ relation.user.uid }}</span>
        <span v-if="relation.is_new" class="cp-user-new">新</span>
      </div>
      <span :title="introduction" class="cp-user-introduction">{{ introduction }}</span>
    </div>
    <v-icon aria-hidden="true" class="cp-user-arrow" size="20">mdi-chevron-right</v-icon>
  </div>
</template>

<script lang="ts" setup>
import TUserFollow from "@comp/app/t-user-follow.vue";
import CpAvatar from "@comp/comiProf/cp-avatar.vue";
import { computed } from "vue";

type CpUserProps = {
  relation: TGApp.BBS.Community.UserRelation;
  action?: TGApp.BBS.Community.UserRelationAction;
  actionLoading?: boolean;
  actionDisabled?: boolean;
};
type CpUserEmits = {
  openProfile: [uid: string];
  followBack: [relation: TGApp.BBS.Community.UserRelation];
  unfollow: [relation: TGApp.BBS.Community.UserRelation];
};

const {
  relation,
  action,
  actionLoading = false,
  actionDisabled = false,
} = defineProps<CpUserProps>();
const emit = defineEmits<CpUserEmits>();
const following = computed<boolean>(
  () => action === "unfollow" || relation.is_follow || relation.is_following,
);
const introduction = computed<string>(() => {
  const value = relation.user.introduce.trim();
  return value || "这个人还没有填写简介";
});

function handleOpenProfile(): void {
  emit("openProfile", relation.user.uid);
}

function handleAction(): void {
  if (action === "follow-back") emit("followBack", relation);
  else if (action === "unfollow") emit("unfollow", relation);
}
</script>

<style lang="scss" scoped>
.cp-user {
  display: flex;
  width: 100%;
  min-width: 0;
  align-items: center;
  padding: 12px 16px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
  color: var(--app-page-content);
  cursor: pointer;
  gap: 8px;
  text-align: left;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    border-color var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    border-color: var(--common-shadow-2);
    background: var(--box-bg-4);
  }
}

.cp-user-content {
  display: flex;
  min-width: 0;
  flex: 1 1 auto;
  flex-direction: column;
  gap: 4px;
}

.cp-user-heading {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;
}

.cp-user-name {
  overflow: hidden;
  min-width: 0;
  flex: 0 1 auto;
  padding: 0;
  border: 0;
  border-radius: 4px;
  background: none;
  color: var(--common-text-title);
  cursor: pointer;
  font-family: var(--font-title);
  font-size: 16px;
  font-weight: normal;
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;

  &:focus-visible {
    outline: 2px solid var(--common-text-title);
    outline-offset: 2px;
  }
}

.cp-user-id {
  flex: 0 0 auto;
  padding: 2px 6px;
  border-radius: 4px;
  background: var(--box-bg-2);
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
  white-space: nowrap;
}

.cp-user-new {
  flex: 0 0 auto;
  padding: 2px 6px;
  border-radius: 4px;
  background: var(--box-bg-3);
  color: var(--common-text-title);
  font-size: 12px;
  line-height: 16px;
  white-space: nowrap;
}

.cp-user-introduction {
  display: -webkit-box;
  overflow: hidden;
  -webkit-box-orient: vertical;
  color: var(--box-text-4);
  font-size: 12px;
  -webkit-line-clamp: 2;
  line-height: 18px;
  overflow-wrap: anywhere;
}

.cp-user-arrow {
  flex: 0 0 auto;
  color: var(--box-text-4);
}

@media (width <= 640px) {
  .cp-user {
    padding: 12px;
  }
}

@media (prefers-reduced-motion: reduce) {
  .cp-user {
    transition: none;
  }
}
</style>
