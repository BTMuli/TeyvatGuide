<!-- 米社用户切换菜单 -->
<template>
  <v-menu location="bottom">
    <template #activator="{ props: menuProps }">
      <button class="sign-user-switch" type="button" v-bind="menuProps">
        <span>{{ nickname }}({{ maskUid(currentUid) }})</span>
        <v-icon size="small">mdi-chevron-down</v-icon>
      </button>
    </template>
    <v-list>
      <v-list-item v-for="ac in users" :key="ac.uid">
        <v-list-item-title>{{ ac.brief.nickname }}</v-list-item-title>
        <v-list-item-subtitle>{{ maskUidTail(ac.brief.uid) }}</v-list-item-subtitle>
        <template #append>
          <div v-if="ac.uid === currentUid" title="当前登录账号">
            <v-icon color="green">mdi-account-check</v-icon>
          </div>
          <button
            v-else
            aria-label="切换用户"
            class="tg-icon-button"
            title="切换用户"
            type="button"
            @click="switchUser(ac.uid)"
          >
            <v-icon aria-hidden="true" icon="mdi-account-convert" size="small" />
          </button>
        </template>
      </v-list-item>
    </v-list>
  </v-menu>
</template>

<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import TSUserAccount from "@Sqlm/userAccount.js";
import useUserStore from "@store/user.js";
import { maskUid, maskUidTail } from "@utils/display/TGUid.js";
import { storeToRefs } from "pinia";
import { onMounted, shallowRef } from "vue";

type Props = {
  nickname: string;
  currentUid: string;
};

type Emits = { "switch-user": [uid: string] };

const props = defineProps<Props>();
const emits = defineEmits<Emits>();

const { uid, briefInfo, cookie, account } = storeToRefs(useUserStore());
const users = shallowRef<Array<TGApp.App.Account.User>>([]);

onMounted(async () => {
  await loadUsers();
});

async function loadUsers(): Promise<void> {
  users.value = await TSUserAccount.account.getAllAccount();
}

async function switchUser(targetUid: string): Promise<void> {
  if (targetUid === props.currentUid) {
    showSnackbar.warn("该账户已经登录，无需切换");
    return;
  }

  const accountGet = await TSUserAccount.account.getAccount(targetUid);
  if (!accountGet) {
    showSnackbar.warn(`未找到${maskUid(targetUid)}的账号信息，请重新登录`);
    return;
  }

  uid.value = targetUid;
  briefInfo.value = accountGet.brief;
  cookie.value = accountGet.cookie;

  const gameAccount = await TSUserAccount.game.getCurAccount(targetUid);
  if (!gameAccount) {
    showSnackbar.warn(`未找到${maskUid(targetUid)}的游戏账号信息，请尝试刷新`);
    return;
  }

  account.value = gameAccount;
  showSnackbar.success(`成功切换到用户${maskUid(targetUid)}`);

  emits("switch-user", targetUid);
}
</script>

<style lang="scss" scoped>
.sign-user-switch {
  display: flex;
  align-items: center;
  padding: 2px 4px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: inherit;
  cursor: pointer;
  font: inherit;
  gap: 4px;
  user-select: none;

  &:hover {
    opacity: 0.8;
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}
</style>
