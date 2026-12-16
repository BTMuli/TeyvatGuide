<!-- 养成计划-目标列表 -->
<template>
  <div class="ucpt-box">
    <div v-if="entries.length === 0" class="ucpt-empty">
      <v-icon size="56">mdi-clipboard-text-outline</v-icon>
      <span>当前计划还没有养成目标</span>
      <v-btn color="var(--tgc-od-orange)" variant="tonal" @click="emits('add')">
        计算并添加第一个目标
      </v-btn>
    </div>

    <Swiper
      v-else
      :key="entries[0].projectId"
      :modules="swiperModules"
      :navigation="true"
      :prevent-clicks="false"
      :prevent-clicks-propagation="false"
      :slides-per-view="'auto'"
      :space-between="12"
      :watch-overflow="true"
      :watchSlidesProgress="true"
      class="ucpt-swiper"
      @progress="revealCards"
    >
      <SwiperSlide
        v-for="(entryView, index) in sortedEntryViews"
        :key="entryView.entry.id"
        class="ucpt-slide"
      >
        <UcPlanTargetCard
          v-if="index < mountedCardCount"
          :can-move-down="entryView.canMoveDown"
          :can-move-up="entryView.canMoveUp"
          :entry="entryView.entry"
          :fulfilled="entryView.fulfilled"
          :has-today-material="entryView.hasTodayMaterial"
          :materials="entryMaterialResults.get(entryView.entry.id) ?? []"
          :conversionOptions="getEntryConversionOptions(entryView.entry)"
          :priority="entryView.priority"
          :progress="entryView.progress"
          @edit="emits('edit', $event)"
          @material="(materialId) => openMaterial(entryView.entry, materialId)"
          @move="moveEntry"
          @remove="emits('remove', $event)"
          @status="emitStatus"
          @summary="openSummary"
        />
      </SwiperSlide>
    </Swiper>
  </div>
  <PboMaterial
    v-if="currentMaterial"
    v-model="materialOverlayVisible"
    :data="currentMaterial"
    eyebrow="养成材料"
    :shareCaption="materialShareCaption"
    :uid
    topOffset="132px"
  >
    <template #before-record>
      <UcMaterialCrafting
        v-if="currentMaterialResult"
        :active="materialOverlayVisible"
        :material="currentMaterialResult"
        :canCraft="currentMaterial.info.convert.length > 0"
        :conversionOptions="currentMaterialConversionOptions"
        topOffset="132px"
        @apply-conversion="(entryKey, intent) => emits('applyConversion', entryKey, intent)"
      />
    </template>
    <template #left>
      <v-btn
        :disabled="currentMaterialIndex === 0"
        aria-label="上一个养成材料"
        class="card-arrow"
        icon="mdi-chevron-left"
        title="上一个养成材料"
        variant="flat"
        @click="switchMaterial(false)"
      />
    </template>
    <template #right>
      <v-btn
        :disabled="currentMaterialIndex === overlayMaterials.length - 1"
        aria-label="下一个养成材料"
        class="card-arrow"
        icon="mdi-chevron-right"
        title="下一个养成材料"
        variant="flat"
        @click="switchMaterial(true)"
      />
    </template>
  </PboMaterial>
  <UcPlanTargetSummaryOverlay
    v-if="currentSummaryEntry"
    v-model="summaryOverlayVisible"
    :bag-materials
    :entry="currentSummaryEntry"
    :entries="sortedEntries"
    :materials="entryMaterialResults.get(currentSummaryEntry.id) ?? []"
    :conversionOptions="currentSummaryConversionOptions"
    :uid
    @select="selectSummaryEntry"
    @apply-conversion="(entryKey, intent) => emits('applyConversion', entryKey, intent)"
    @reset-conversions="emits('resetConversions', $event)"
  />
</template>

<script lang="ts" setup>
import "swiper/css";
import "swiper/css/navigation";

import PboMaterial from "@comp/pageBag/pbo-material.vue";
import UcMaterialCrafting from "@comp/userCalc/uc-material-crafting.vue";
import UcPlanTargetCard from "@comp/userCalc/uc-plan-target-card.vue";
import UcPlanTargetSummaryOverlay from "@comp/userCalc/uc-plan-target-summary-overlay.vue";
import { maskUid } from "@utils/display/TGUid.js";
import {
  getCultivationEntryKey,
  getServerDay,
  isMaterialAvailableToday,
} from "@utils/game/cultivationPlan.js";
import type { Swiper as SwiperInstance } from "swiper";
import { A11y, Navigation } from "swiper/modules";
import { Swiper, SwiperSlide } from "swiper/vue";
import { computed, nextTick, ref, shallowRef, watch } from "vue";

import { WikiMaterialData } from "@/data/index.js";
import type { MaterialInfo } from "@/pages/common/PageBagMaterial.vue";

/**
 * 养成计划目标列表属性。
 * @since Beta v0.13.0
 */
type UcPlanTargetListProps = {
  bagMaterials: ReadonlyMap<number, TGApp.Sqlite.UserBag.MaterialTable>;
  entryMaterials: ReadonlyMap<string, Array<TGApp.App.UserCalc.ResultMaterial>>;
  conversionOptions?: ReadonlyArray<TGApp.App.UserCalc.ConversionOption>;
  entries: Array<TGApp.Sqlite.Cultivation.EntryWithItems>;
  inventory: ReadonlyMap<number, number>;
  timezone: number;
  uid: number;
};

/**
 * 养成计划目标列表事件。
 * @since Beta v0.13.0
 */
type UcPlanTargetListEmits = {
  add: [];
  edit: [entry: TGApp.Sqlite.Cultivation.EntryWithItems];
  remove: [entry: TGApp.Sqlite.Cultivation.EntryWithItems];
  reorder: [entryIds: Array<string>];
  applyConversion: [entryKey: string, intent: TGApp.App.UserCalc.ConversionIntent];
  resetConversions: [options: ReadonlyArray<TGApp.App.UserCalc.ConversionOption>];
  status: [
    entry: TGApp.Sqlite.Cultivation.EntryWithItems,
    status: TGApp.Sqlite.Cultivation.EntryStatus,
  ];
};

/**
 * 养成目标卡片的派生展示状态。
 * @since Beta v0.14.2
 */
type EntryViewState = {
  canMoveDown: boolean;
  canMoveUp: boolean;
  entry: TGApp.Sqlite.Cultivation.EntryWithItems;
  fulfilled: boolean;
  hasTodayMaterial: boolean;
  priority: number;
  progress: number;
  sortRank: number;
};

const props = defineProps<UcPlanTargetListProps>();
const emits = defineEmits<UcPlanTargetListEmits>();
const swiperModules = [A11y, Navigation];
const mountedCardCount = ref<number>(1);
const materialOverlayVisible = ref<boolean>(false);
const summaryOverlayVisible = ref<boolean>(false);
const currentMaterial = shallowRef<MaterialInfo>();
const currentMaterialEntryId = ref<string>();
const overlayMaterials = shallowRef<Array<MaterialInfo>>([]);
const currentSummaryEntry = shallowRef<TGApp.Sqlite.Cultivation.EntryWithItems>();
const currentMaterialIndex = ref<number>(0);

watch(
  () => props.entries[0]?.projectId,
  () => {
    mountedCardCount.value = 1;
  },
);

// 保留所有滑块用于测量和导航，只挂载到可见区域的下一张，回滑时复用已展开的卡片。
function revealCards(swiper: SwiperInstance): void {
  const lastVisible = swiper.visibleSlidesIndexes?.at(-1);
  if (lastVisible === undefined) return;
  mountedCardCount.value = Math.max(mountedCardCount.value, lastVisible + 2);
}

const entryMaterialResults = computed<
  ReadonlyMap<string, Array<TGApp.App.UserCalc.ResultMaterial>>
>(() => props.entryMaterials);
const activeEntries = computed<Array<TGApp.Sqlite.Cultivation.EntryWithItems>>(() =>
  props.entries.filter((entry) => entry.status === "active").sort(comparePersistentEntries),
);
const sortedEntryViews = computed<Array<EntryViewState>>(() => {
  const serverDay = getServerDay(props.timezone);
  const activeEntryIndexes = new Map(activeEntries.value.map((entry, index) => [entry.id, index]));
  return props.entries
    .map((entry) => {
      const materials = entryMaterialResults.value.get(entry.id) ?? [];
      const progress = calculateEntryProgress(entry, materials);
      const fulfilled = entry.status === "completed" || progress >= 100;
      const hasTodayMaterial = materials.some(
        (material) =>
          material.missing > 0 &&
          isMaterialAvailableToday(material.id, serverDay, WikiMaterialData),
      );
      const sortRank = entry.status === "completed" ? 2 : fulfilled ? 1 : 0;
      const activeIndex = activeEntryIndexes.get(entry.id) ?? -1;
      return {
        canMoveDown: activeIndex >= 0 && activeIndex < activeEntries.value.length - 1,
        canMoveUp: activeIndex > 0,
        entry,
        fulfilled,
        hasTodayMaterial,
        priority: activeIndex >= 0 ? activeIndex + 1 : 0,
        progress,
        sortRank,
      };
    })
    .sort(compareEntryViews);
});
function getEntryConversionOptions(
  entry: TGApp.Sqlite.Cultivation.EntryWithItems,
): Array<TGApp.App.UserCalc.ConversionOption> {
  const entryKey = getCultivationEntryKey(entry);
  return (props.conversionOptions ?? []).filter((option) => option.entryKey === entryKey);
}

const currentSummaryConversionOptions = computed<Array<TGApp.App.UserCalc.ConversionOption>>(() => {
  const entry = currentSummaryEntry.value;
  if (!entry) return [];
  return getEntryConversionOptions(entry);
});
const currentMaterialConversionOptions = computed<Array<TGApp.App.UserCalc.ConversionOption>>(
  () => {
    const entry = props.entries.find((item) => item.id === currentMaterialEntryId.value);
    return entry ? getEntryConversionOptions(entry) : [];
  },
);
const currentMaterialResult = computed<TGApp.App.UserCalc.ResultMaterial | undefined>(() => {
  if (!currentMaterialEntryId.value || !currentMaterial.value) return undefined;
  return entryMaterialResults.value
    .get(currentMaterialEntryId.value)
    ?.find((material) => material.id === currentMaterial.value?.info.id);
});

const sortedEntries = computed<Array<TGApp.Sqlite.Cultivation.EntryWithItems>>(() =>
  sortedEntryViews.value.map(({ entry }) => entry),
);
const materialShareCaption = computed<string>(() => {
  const material = currentMaterial.value;
  if (!material) return "";
  return `${material.info.name} · 第 ${currentMaterialIndex.value + 1} / ${overlayMaterials.value.length} 项 · UID ${maskUid(props.uid)}`;
});

function calculateEntryProgress(
  entry: TGApp.Sqlite.Cultivation.EntryWithItems,
  materials: ReadonlyArray<TGApp.App.UserCalc.ResultMaterial>,
): number {
  if (entry.status === "completed") return 100;
  if (entry.items.length === 0) return 100;
  if (materials.length === 0) return 0;
  const progress = materials.reduce((total, material) => total + material.progress, 0);
  return Math.min(progress / materials.length, 100);
}

function compareEntryViews(a: EntryViewState, b: EntryViewState): number {
  const rankDiff = a.sortRank - b.sortRank;
  if (rankDiff !== 0) return rankDiff;
  if (a.sortRank === 0) {
    const availabilityDiff = Number(b.hasTodayMaterial) - Number(a.hasTodayMaterial);
    if (availabilityDiff !== 0) return availabilityDiff;
  }
  return comparePersistentEntries(a.entry, b.entry);
}

function comparePersistentEntries(
  a: TGApp.Sqlite.Cultivation.EntryWithItems,
  b: TGApp.Sqlite.Cultivation.EntryWithItems,
): number {
  const sortOrderDiff = a.sortOrder - b.sortOrder;
  if (sortOrderDiff !== 0) return sortOrderDiff;
  const createdDiff = a.created.localeCompare(b.created);
  if (createdDiff !== 0) return createdDiff;
  return a.id.localeCompare(b.id);
}

function emitOrder(entries: Array<TGApp.Sqlite.Cultivation.EntryWithItems>): void {
  emits(
    "reorder",
    entries.map((entry) => entry.id),
  );
}

function moveEntry(entryId: string, position: -1 | 1 | "bottom" | "top"): void {
  const entry = props.entries.find((item) => item.id === entryId);
  if (!entry || entry.status !== "active") return;
  const entries = [...activeEntries.value];
  const currentIndex = entries.findIndex((item) => item.id === entryId);
  const nextIndex =
    position === "top" ? 0 : position === "bottom" ? entries.length - 1 : currentIndex + position;
  if (currentIndex < 0 || nextIndex < 0 || nextIndex >= entries.length) return;
  const [movedEntry] = entries.splice(currentIndex, 1);
  entries.splice(nextIndex, 0, movedEntry);
  let activeIndex = 0;
  emitOrder(
    [...props.entries]
      .sort(comparePersistentEntries)
      .map((item) => (item.status === "active" ? (entries[activeIndex++] ?? item) : item)),
  );
}

async function openSummary(entry: TGApp.Sqlite.Cultivation.EntryWithItems): Promise<void> {
  summaryOverlayVisible.value = false;
  currentSummaryEntry.value = entry;
  await nextTick();
  if (currentSummaryEntry.value.id === entry.id) summaryOverlayVisible.value = true;
}

function selectSummaryEntry(entry: TGApp.Sqlite.Cultivation.EntryWithItems): void {
  currentSummaryEntry.value = entry;
}

function emitStatus(
  entry: TGApp.Sqlite.Cultivation.EntryWithItems,
  status: TGApp.Sqlite.Cultivation.EntryStatus,
): void {
  emits("status", entry, status);
}

function getBagMaterial(materialId: number): TGApp.Sqlite.UserBag.MaterialTable {
  return (
    props.bagMaterials.get(materialId) ?? {
      count: props.inventory.get(materialId) ?? 0,
      id: materialId,
      uid: props.uid,
      updated: "",
    }
  );
}

/** 与目标卡片 displayMaterials 同序：使用分配结果，缺料优先 */
function buildEntryMaterials(entry: TGApp.Sqlite.Cultivation.EntryWithItems): Array<MaterialInfo> {
  const results = entryMaterialResults.value.get(entry.id) ?? [];
  const materials =
    results.length > 0
      ? results
      : entry.items.map((item) => ({ id: item.materialId, missing: item.required }));
  return materials
    .map((item) => {
      const info = WikiMaterialData.find((material) => material.id === item.id);
      if (info === undefined) return undefined;
      return { info, tb: getBagMaterial(item.id), missing: item.missing };
    })
    .filter((material): material is MaterialInfo & { missing: number } => material !== undefined)
    .sort((a, b) => Number(a.missing === 0) - Number(b.missing === 0))
    .map(({ info, tb }) => ({ info, tb }));
}

async function openMaterial(
  entry: TGApp.Sqlite.Cultivation.EntryWithItems,
  materialId: number,
): Promise<void> {
  const materials = buildEntryMaterials(entry);
  const index = materials.findIndex((material) => material.info.id === materialId);
  if (index < 0) return;
  materialOverlayVisible.value = false;
  currentMaterialEntryId.value = entry.id;
  overlayMaterials.value = materials;
  currentMaterialIndex.value = index;
  currentMaterial.value = materials[index];
  await nextTick();
  if (currentMaterial.value?.info.id === materialId) materialOverlayVisible.value = true;
}

function switchMaterial(isNext: boolean): void {
  const nextIndex = currentMaterialIndex.value + (isNext ? 1 : -1);
  if (nextIndex < 0 || nextIndex >= overlayMaterials.value.length) return;
  currentMaterialIndex.value = nextIndex;
  currentMaterial.value = overlayMaterials.value[nextIndex];
}
</script>

<style lang="scss" scoped>
.ucpt-box {
  position: relative;
  display: flex;
  height: 100%;
  min-height: 0;
  flex-direction: column;
  gap: 12px;
}

.ucpt-empty {
  display: flex;
  min-height: 280px;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  border: 1px dashed var(--common-shadow-2);
  border-radius: 8px;
  color: var(--common-text-sub);
  gap: 12px;
}

.ucpt-swiper {
  --swiper-navigation-color: var(--tgc-od-orange);

  width: 100%;
  height: 100%;
  min-height: 0;
  flex: 1;

  :deep(.swiper-button-prev),
  :deep(.swiper-button-next) {
    z-index: 4;
    width: 40px;
    height: 40px;
    box-sizing: border-box;
    padding: 10px;
    border: 1px solid var(--common-shadow-2);
    border-radius: 8px;
    margin-top: -20px;
    background: var(--box-bg-1);
    box-shadow: 0 0 4px var(--common-shadow-4);
    color: var(--box-text-2);
    opacity: 1;

    &:hover {
      border-color: var(--common-shadow-2);
      background: var(--box-bg-2);
      transform: scale(1.06);
    }

    &:active {
      transform: scale(0.94);
    }

    &.swiper-button-disabled {
      opacity: 0.38;
    }
  }

  :deep(.swiper-button-prev) {
    left: 3px;
  }

  :deep(.swiper-button-next) {
    right: 3px;
  }
}

.ucpt-slide {
  width: min(420px, calc(100vw - 112px));
  height: 100%;
}

.card-arrow {
  width: 40px;
  height: 40px;
  flex-shrink: 0;
  border: 1px solid var(--common-shadow-2);
  border-radius: 8px;
  background: var(--box-bg-1);
  color: var(--box-text-2);
}

@media (width <= 600px) {
  .ucpt-slide {
    width: calc(100vw - 96px);
  }
}
</style>
