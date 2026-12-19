<template>
  <TwgCatalog
    v-model:search="searchKeyword"
    v-model:showOwnership="showOwnership"
    :count="visibleCards.length"
    :loading="ownershipLoading"
    icon="mdi-account-search"
    search-placeholder="搜索角色名称"
    showOwnershipToggle
    title="角色图鉴"
    unit="位角色"
    @filter="showSelect = true"
    @reset="resetCatalog"
  >
    <template #list>
      <TwcListItem
        v-for="item in visibleCards"
        :key="item.id"
        v-model:curItem="curItem"
        :data="item"
        :dimmed="showOwnership && ownershipReady && !ownedIds.has(item.id)"
        mode="character"
        @click="switchC(item)"
      />
    </template>
    <Transition mode="out-in" name="twg-detail">
      <TwcCharacter :key="curItem.id" :item="curItem" />
    </Transition>
  </TwgCatalog>
  <TwoSelectC v-model="showSelect" v-model:reset="resetSelect" @select-c="handleSelect" />
</template>
<script lang="ts" setup>
import showDialog from "@comp/func/dialog.js";
import showSnackbar from "@comp/func/snackbar.js";
import TwcCharacter from "@comp/pageWiki/twc-character.vue";
import TwcListItem from "@comp/pageWiki/twc-list-item.vue";
import TwgCatalog from "@comp/pageWiki/twg-catalog.vue";
import TwoSelectC, { type SelectedCValue } from "@comp/pageWiki/two-select-c.vue";
import { useWikiOwnership } from "@hooks/useWikiOwnership.js";
import useUserStore from "@store/user.js";
import { toObcPage } from "@utils/app/TGWindow.js";
import { computed, ref, shallowRef, watch } from "vue";
import { useRoute, useRouter } from "vue-router";

import { AppCharacterData } from "@/data/index.js";

// 先按star降序，再按元素排序，再按id降序
const appCData = AppCharacterData.sort(
  (a, b) =>
    (b.star % 100) - (a.star % 100) ||
    new Date(b.release).getTime() - new Date(a.release).getTime() ||
    b.id - a.id,
);

const route = useRoute();
const router = useRouter();
const userStore = useUserStore();
const {
  showOwnership,
  ready: ownershipReady,
  ownedIds,
  loading: ownershipLoading,
} = useWikiOwnership("character", () => userStore.account.gameUid);
const showSelect = ref<boolean>(false);
const resetSelect = ref<boolean>(false);
const searchKeyword = ref<string | null>("");
const cardsInfo = shallowRef<Array<TGApp.App.Character.WikiBriefInfo>>(appCData);
const visibleCards = computed<Array<TGApp.App.Character.WikiBriefInfo>>(() => {
  const keyword = searchKeyword.value?.trim().toLocaleLowerCase() ?? "";
  if (keyword.length === 0) return cardsInfo.value;
  return cardsInfo.value.filter((item) => item.name.toLocaleLowerCase().includes(keyword));
});
const curItem = shallowRef<TGApp.App.Character.WikiBriefInfo>({
  costumes: [],
  id: 0,
  contentId: 0,
  name: "",
  title: "",
  area: "",
  team: [],
  birthday: [0, 0],
  star: 0,
  element: "",
  release: "",
  weapon: "",
  nameCard: "",
});

function loadCurItem(id: string): void {
  if (id === "0") {
    curItem.value = cardsInfo.value[0];
    return;
  }
  const item = cardsInfo.value.find((item) => item.id.toString() === id);
  if (item) {
    curItem.value = item;
    return;
  }
  showSnackbar.warn(`角色 ${id} 不存在`);
  curItem.value = cardsInfo.value[0];
}

watch(
  () => route.params.id,
  (newId) => loadCurItem((newId ?? 0).toString()),
  { immediate: true },
);

watch(
  () => resetSelect.value,
  (val) => {
    if (val) cardsInfo.value = appCData;
  },
);

function handleSelect(val: SelectedCValue): void {
  showSelect.value = false;
  const filterC = AppCharacterData.filter((item) => {
    const hasExtraCostume = item.costumes.some((costume) => !costume.isDefault);
    if (val.costume.length === 1 && !val.costume.includes(hasExtraCostume.toString())) return false;
    if (val.star.length > 0 && !val.star.includes(item.star % 100)) return false;
    if (val.weapon.length > 0 && !val.weapon.includes(item.weapon)) return false;
    if (val.elements.length > 0 && !val.elements.includes(item.element)) return false;
    if (val.team.length > 0 && !val.team.some((team) => item.team.includes(team))) return false;
    return !(val.area.length > 0 && !val.area.includes(item.area));
  });
  if (filterC.length === 0) {
    showSnackbar.warn("未找到符合条件的角色");
    return;
  }
  showSnackbar.success(`筛选出符合条件的角色 ${filterC.length} 个`);
  cardsInfo.value = filterC;
}

function resetCatalog(): void {
  const hasFilter = cardsInfo.value !== appCData;
  showOwnership.value = false;
  searchKeyword.value = "";
  cardsInfo.value = appCData;
  if (hasFilter) resetSelect.value = true;
}

async function switchC(item: TGApp.App.Character.WikiBriefInfo): Promise<void> {
  const outerIdList: ReadonlyArray<number> = [
    10000005, // 空
    10000007, // 荧
    10000117, // 奇偶·男性
    10000118, // 奇偶·女性
  ];
  if (outerIdList.includes(item.id)) {
    await toOuter(item);
    return;
  }
  curItem.value = item;
  await router.replace({ params: { id: item.id.toString() } });
}

async function toOuter(item?: TGApp.App.Character.WikiBriefInfo): Promise<void> {
  if (!item) return;
  if (item.contentId === 0) {
    showSnackbar.warn(`角色 ${item.name} 暂无观测枢页面`);
    return;
  }
  const openCheck = await showDialog.check(`角色 ${item.name} 暂无数据`, "是否打开观测枢页面？");
  if (!openCheck) {
    showSnackbar.cancel("已取消打开观测枢页面");
    return;
  }
  await toObcPage(item.contentId);
}
</script>
