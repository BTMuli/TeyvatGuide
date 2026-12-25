<!-- 角色WIKI详情 -->
<template>
  <div v-if="data !== undefined" class="twc-box">
    <div class="twc-summary">
      <div class="twc-brief">
        <TItembox :model-value="box" />
        <div class="twc-brief-info">
          <div class="twc-bi-top">
            <div class="twc-bi-title">
              <span>{{ data.name }}</span>
              <span>{{ data.title }}</span>
              <div class="twc-bi-title-actions">
                <button
                  v-if="props.item.contentId !== 0"
                  aria-label="前往观测枢"
                  class="tg-icon-button"
                  title="前往观测枢"
                  type="button"
                  @click="toWiki()"
                >
                  <img alt="" src="/platforms/mhy/observer.webp" />
                </button>
                <v-btn
                  :class="{ planned: inPlan }"
                  :icon="inPlan ? 'mdi-clipboard-check-outline' : 'mdi-calculator-variant-outline'"
                  :title="inPlan ? '编辑养成计划目标' : '养成计算'"
                  aria-label="养成计算"
                  class="twc-bi-calc"
                  density="compact"
                  size="x-small"
                  variant="text"
                  @click="showCalc = true"
                />
              </div>
            </div>
            <div class="twc-bi-desc">{{ data.description }}</div>
          </div>
          <div class="twc-bi-grid">
            <div class="twc-big-item">
              <span>{{ data.elePrefix }}</span>
              <span>{{ data.element }}</span>
            </div>
            <div class="twc-big-item">
              <span>命之座</span>
              <span>{{ data.brief.constellation }}</span>
            </div>
            <div class="twc-big-item">
              <span>所属</span>
              <span>
                {{ data.area === data.brief.camp ? data.area : `${data.area}·${data.brief.camp}` }}
              </span>
            </div>
            <div
              class="twc-big-item active"
              title="点击查看生日画片"
              @click="toBirth(data.brief.birth)"
            >
              <span>生日</span>
              <span>{{ data.brief.birth }}</span>
            </div>
          </div>
          <div class="twc-bi-grid">
            <div class="twc-big-item">
              <span>汉语CV</span>
              <span>{{ data.brief.cv.cn }}</span>
            </div>
            <div class="twc-big-item">
              <span>日语CV</span>
              <span>{{ data.brief.cv.jp }}</span>
            </div>
            <div class="twc-big-item">
              <span>英语CV</span>
              <span>{{ data.brief.cv.en }}</span>
            </div>
            <div class="twc-big-item">
              <span>韩语CV</span>
              <span>{{ data.brief.cv.kr }}</span>
            </div>
          </div>
        </div>
      </div>
      <TopNameCard v-if="nameCard" :data="nameCard" @selected="showNc = !showNc" />
      <PwMaterialList :data="data.materials" />
    </div>
    <v-divider />
    <div class="twc-detail-area">
      <div ref="scrollArea" class="twc-scroll" @character-link="followCharacterLink">
        <!-- 衣装 -->
        <section id="wiki-character-costumes" class="twc-detail-section">
          <header class="twc-section-header">
            <h2>衣装</h2>
          </header>
          <TwcCostumes v-model:selected="selectedCostume" :costumes />
        </section>
        <!-- 命座 -->
        <section
          id="wiki-character-constellations"
          :class="{ highlighted: highlightedSection === 'constellations' }"
          class="twc-detail-section"
        >
          <header class="twc-section-header">
            <h2>命座</h2>
            <div v-if="curConstellation" class="twc-section-current">
              <img
                :src="`/icon/constellations/${curConstellation.Icon}.webp`"
                alt=""
                aria-hidden="true"
              />
              <span :data-name="curConstellation.Name">{{ curConstellation.Name }}</span>
            </div>
          </header>
          <TwcConstellations v-model:selected="selectedTalent" :data="data.constellation" />
        </section>
        <!-- 技能 -->
        <section
          id="wiki-character-skills"
          :class="{ highlighted: highlightedSection === 'skills' }"
          class="twc-detail-section"
        >
          <header class="twc-section-header">
            <h2>技能</h2>
            <div v-if="currentSkill" class="twc-section-current">
              <img :src="`/icon/talents/${currentSkill.icon}.webp`" alt="" aria-hidden="true" />
              <span :data-name="currentSkill.name">{{ currentSkill.name }}</span>
            </div>
          </header>
          <TwcSkills v-model:selected="selectedSkill" :data="data.skills" />
        </section>
        <!-- 料理 -->
        <section v-if="data.food" id="wiki-character-food" class="twc-detail-section">
          <header class="twc-section-header">
            <h2>料理</h2>
          </header>
          <TwcFood :food="data.food" />
        </section>
        <!-- 语音 -->
        <section id="wiki-character-talks" class="twc-detail-section">
          <header class="twc-section-header">
            <h2>语音</h2>
          </header>
          <v-tabs v-model="talksTab" class="twc-detail-tabs" density="compact" show-arrows>
            <v-tab v-for="(item, index) in data.talks" :key="item.group" :value="index">
              {{ item.group }}
            </v-tab>
          </v-tabs>
          <v-window v-model="talksTab" :transition="false" class="twc-text-window">
            <v-window-item
              v-for="(item, index) in data.talks"
              :key="item.group"
              :value="index"
              class="twc-text-window-item"
            >
              <div v-for="talk in item.list" :key="talk.title" class="twc-text-talk">
                <div class="twc-text-heading">
                  <span class="twc-text-title">{{ talk.title }}</span>
                  <span v-if="talk.unlock.length" class="twc-text-unlock">
                    <span
                      v-for="condition in talk.unlock"
                      :key="condition"
                      class="twc-text-unlock-tag"
                    >
                      <v-icon aria-hidden="true" icon="mdi-lock" size="12" />
                      {{ condition }}
                    </span>
                  </span>
                </div>
                <div class="twc-text-talk-content">
                  <span v-html="parseHtmlText(talk.talk)" />
                </div>
              </div>
            </v-window-item>
          </v-window>
        </section>
        <!-- 故事 -->
        <section id="wiki-character-stories" class="twc-detail-section">
          <header class="twc-section-header">
            <h2>故事</h2>
          </header>
          <v-tabs v-model="storiesTab" class="twc-detail-tabs" density="compact" show-arrows>
            <v-tab v-for="(item, index) in data.stories" :key="index" :value="index">
              {{ item.Title }}
            </v-tab>
          </v-tabs>
          <v-window v-model="storiesTab" :transition="false" class="twc-text-window">
            <v-window-item
              v-for="(item, index) in data.stories"
              :key="item.Title"
              :value="index"
              class="twc-text-content"
            >
              <div class="twc-text-heading twc-text-story-heading">
                <span class="twc-text-title">{{ item.Title }}</span>
                <span v-if="item.unlock.length" class="twc-text-unlock">
                  <span
                    v-for="condition in item.unlock"
                    :key="condition"
                    class="twc-text-unlock-tag"
                  >
                    <v-icon aria-hidden="true" icon="mdi-lock" size="8" />
                    {{ condition }}
                  </span>
                </span>
              </div>
              <span>{{ item.Context }}</span>
            </v-window-item>
          </v-window>
        </section>
      </div>
    </div>
    <TFloatingToc :items="tocItems" class="twc-toc" contained label="角色图鉴详情目录" />
    <ToNameCard v-if="hasNc" v-model="showNc" :data="nameCard" />
    <PwCultivationCalc v-model="showCalc" v-model:inPlan="inPlan" :character="data" />
  </div>
</template>
<script lang="ts" setup>
import TFloatingToc, { type FloatingTocItem } from "@comp/app/t-floating-toc.vue";
import TItembox, { type TItemBoxData } from "@comp/app/t-item-box.vue";
import ToNameCard from "@comp/app/to-nameCard.vue";
import TopNameCard from "@comp/app/top-nameCard.vue";
import showSnackbar from "@comp/func/snackbar.js";
import TwcCostumes from "@comp/pageWiki/twc-costumes.vue";
import { toObcPage } from "@utils/app/TGWindow.js";
import { parseHtmlText } from "@utils/common/toolFunc.js";
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  shallowRef,
  useTemplateRef,
  watch,
} from "vue";
import { useRouter } from "vue-router";

import PwCultivationCalc from "./pw-cultivation-calc.vue";
import PwMaterialList from "./pw-material-list.vue";
import TwcConstellations from "./twc-constellations.vue";
import TwcFood from "./twc-food.vue";
import TwcSkills from "./twc-skills.vue";

import { AppCharacterData, AppNameCardsData, getWikiCharacterById } from "@/data/index.js";

type TwcCharacterProps = { item: TGApp.App.Character.WikiBriefInfo };

const props = defineProps<TwcCharacterProps>();
const router = useRouter();

const hasNc = ref<boolean>(false);
const showNc = ref<boolean>(false);
const showCalc = ref<boolean>(false);
const inPlan = ref<boolean>(false);
const nameCard = shallowRef<TGApp.App.NameCard.Item>();
const data = shallowRef<TGApp.App.Character.WikiItem>();
const costumes = shallowRef<Array<TGApp.App.Character.Costume>>([]);
const box = computed<TItemBoxData>(() => ({
  bg: `/icon/bg/${data.value?.star ?? 5}-Star.webp`,
  icon: `/WIKI/character/${data.value?.id ?? 10000005}.webp`,
  size: "120px",
  height: "120px",
  display: "inner",
  lt: `/icon/element/${data.value?.element ?? "风"}元素.webp`,
  ltSize: "25px",
  innerText: "",
  innerIcon: `/icon/weapon/${data.value?.weapon}.webp`,
  clickable: false,
}));

const talksTab = ref<number>(0);
const storiesTab = ref<number>(0);
const selectedCostume = ref<number>(0);
const selectedTalent = ref<string>("");
const selectedSkill = ref<string>("");
const scrollArea = useTemplateRef<HTMLDivElement>("scrollArea");
const highlightedSection = ref<"skills" | "constellations">();
const tocItems = computed<Array<FloatingTocItem>>(() => {
  const costume = costumes.value.find((item) => item.id === selectedCostume.value);
  const constellation = curConstellation.value ?? data.value?.constellation[0];
  const skill = currentSkill.value ?? data.value?.skills[0];
  const items: Array<FloatingTocItem> = [
    {
      id: "wiki-character-costumes",
      label: "衣装",
      icon: "mdi-hanger",
      image: costume && !costume.isDefault ? `/WIKI/costume/${costume.id}_side.webp` : undefined,
      imageFilter: false,
    },
    {
      id: "wiki-character-constellations",
      label: "命座",
      icon: "mdi-star-four-points-outline",
      image: constellation ? `/icon/constellations/${constellation.Icon}.webp` : undefined,
    },
    {
      id: "wiki-character-skills",
      label: "技能",
      icon: "mdi-sword-cross",
      image: skill ? `/icon/talents/${skill.icon}.webp` : undefined,
    },
  ];
  if (data.value?.food) {
    items.push({ id: "wiki-character-food", label: "料理", icon: "mdi-food" });
  }
  items.push(
    { id: "wiki-character-talks", label: "语音", icon: "mdi-microphone-outline" },
    { id: "wiki-character-stories", label: "故事", icon: "mdi-book-open-page-variant-outline" },
  );
  return items;
});
let loadId = 0;
const curConstellation = computed<TGApp.Plugins.Hutao.Character.RhisdTalent | undefined>(() =>
  data.value?.constellation.find((item) => item.Name === selectedTalent.value),
);
const currentSkill = computed<TGApp.App.Character.WikiSkill | undefined>(() =>
  data.value?.skills.find((item) => item.name === selectedSkill.value),
);

onMounted(() => void loadData());
onBeforeUnmount(clearHighlight);

watch([selectedSkill, selectedTalent], clearHighlight, { flush: "sync" });

watch(
  () => props.item,
  () => void loadData(),
);

function clearHighlight(): void {
  document.removeEventListener("click", handleHighlightClick, true);
  highlightedSection.value = undefined;
}

function handleHighlightClick(event: MouseEvent): void {
  const tab = scrollArea.value?.querySelector(".highlighted .v-tab--selected");
  if (tab && event.composedPath().includes(tab)) return;
  clearHighlight();
}

type CharacterLinkTarget = {
  section: "skills" | "constellations";
  name: string;
  element: Element;
};

function resolveCharacterLinkTarget(
  detail: string,
  wikiData: TGApp.App.Character.WikiItem,
  area: HTMLDivElement,
): CharacterLinkTarget | undefined {
  const match = /^(P|S|TE?)(\d+)$/.exec(detail);
  if (!match) return undefined;
  const id = Number(match[2]);
  const isConstellation = match[1].startsWith("T");
  const section = isConstellation ? "constellations" : "skills";
  const name = isConstellation
    ? wikiData.constellation.find((item) => item.Id === id)?.Name
    : wikiData.skills.find((item) => item.id === id)?.name;
  const element = area.querySelector(`#wiki-character-${section}`);
  if (!name || !element) return undefined;
  return { section, name, element };
}

async function followCharacterLink(event: CustomEvent<string>): Promise<void> {
  const area = scrollArea.value;
  if (!data.value || !area) return;
  const target = resolveCharacterLinkTarget(event.detail, data.value, area);
  if (!target) return;
  event.preventDefault();

  // 先重置上次的高亮，再定位。VWindow 会在切换时保存并恢复父容器的滚动位置。
  clearHighlight();
  await nextTick();
  if (area !== scrollArea.value) return;
  area.scrollTo({
    top:
      area.scrollTop +
      target.element.getBoundingClientRect().top -
      area.getBoundingClientRect().top,
    behavior: "instant",
  });
  if (target.section === "constellations") selectedTalent.value = target.name;
  else selectedSkill.value = target.name;
  highlightedSection.value = target.section;
  document.addEventListener("click", handleHighlightClick, true);
}

async function loadData(): Promise<void> {
  const currentLoadId = ++loadId;
  const { id, name } = props.item;
  resetDetailState();
  const res = await getWikiCharacterById(id);
  if (currentLoadId !== loadId) return;
  if (!res) {
    showSnackbar.warn(`未获取到角色 ${name} 的 Wiki 数据`);
    return;
  }
  data.value = res;
  const appC = AppCharacterData.find((i) => i.name === res.name);
  if (appC !== undefined) {
    nameCard.value = AppNameCardsData.find((i) => i.name === appC.nameCard);
    hasNc.value = nameCard.value !== undefined;
    costumes.value = [...appC.costumes].sort((a, b) => a.id - b.id);
  }
  await nextTick();
  if (currentLoadId !== loadId) return;
  scrollArea.value?.scrollTo({ top: 0 });
  showSnackbar.success(`成功获取角色 ${name} 的 Wiki 数据`);
}

function resetDetailState(): void {
  clearHighlight();
  data.value = undefined;
  hasNc.value = false;
  showNc.value = false;
  nameCard.value = undefined;
  costumes.value = [];
  talksTab.value = 0;
  storiesTab.value = 0;
  selectedCostume.value = 0;
  selectedTalent.value = "";
  selectedSkill.value = "";
  showCalc.value = false;
  inPlan.value = false;
}

async function toWiki(): Promise<void> {
  if (props.item.contentId === 0) {
    showSnackbar.warn(`角色 ${props.item.name} 暂无详情`);
    return;
  }
  await toObcPage(props.item.contentId);
}

async function toBirth(date: string): Promise<void> {
  const birth = date.replace("月", "/").replace("日", "");
  await router.push({ name: "留影叙佳期", params: { date: birth } });
}
</script>
<style lang="scss" scoped>
.twc-box {
  position: relative;
  display: grid;
  height: 100%;
  min-height: 0;
  margin: 0 auto;
  grid-template-columns: minmax(0, 1fr);
  grid-template-rows: auto auto minmax(0, 1fr);
  row-gap: 8px;
}

.twc-summary {
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  gap: 8px;
}

.twc-detail-area {
  min-height: 0;
}

.twc-toc {
  // 保持目录挂在详情容器，以第三行滚动区域作为绝对定位范围。
  grid-area: 3 / 1 / 4 / 2;
}

.twc-scroll {
  display: flex;
  overflow: hidden auto;
  height: 100%;
  min-height: 0;
  flex-direction: column;
  gap: 8px;
}

.twc-brief {
  display: flex;
  align-items: flex-start;
  padding: 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
  column-gap: 12px;
}

.twc-brief-info {
  position: relative;
  display: flex;
  width: 100%;
  min-height: 100px;
  flex-direction: column;
  justify-content: space-between;
  gap: 4px;
}

.twc-bi-top {
  display: flex;
  flex-direction: column;
}

.twc-bi-title {
  position: relative;
  display: flex;
  width: fit-content;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  color: var(--common-text-title);
  column-gap: 8px;
  font-family: var(--font-title);
  font-size: 20px;
  font-weight: normal;

  img {
    width: 20px;
    height: 20px;
    cursor: pointer;
    object-fit: contain;
  }
}

.twc-bi-title-actions {
  display: flex;
  align-items: center;
  column-gap: 4px;
}

.twc-bi-calc {
  width: 20px;
  min-width: 20px;
  height: 20px;
  padding: 0;
  color: var(--tgc-od-orange);

  &.planned {
    color: var(--tgc-od-green);
  }
}

.twc-bi-desc {
  display: flex;
  align-items: flex-end;
  font-size: 14px;
  opacity: 0.8;
}

.twc-bi-grid {
  position: relative;
  display: flex;
  width: 100%;
  flex-wrap: wrap;
  gap: 4px 16px;
}

.twc-big-item {
  display: flex;
  column-gap: 4px;
}

.twc-big-item.active {
  cursor: pointer;
}

.twc-big-item :nth-child(1) {
  font-weight: bold;
}

.twc-detail-section {
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  padding: 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
  gap: 8px;
}

.twc-section-header {
  display: flex;
  min-height: 24px;
  align-items: center;
  justify-content: space-between;
  gap: 12px;

  h2 {
    margin: 0;
    color: var(--common-text-title);
    font-family: var(--font-title);
    font-size: 16px;
    font-weight: normal;
    line-height: 22px;
  }
}

.twc-section-current {
  display: flex;
  min-width: 0;
  align-items: center;
  color: var(--box-text-2);
  column-gap: 8px;
  font-size: 14px;
  line-height: 20px;

  img {
    width: 24px;
    height: 24px;
    flex-shrink: 0;
    filter: var(--icon-filter);
    object-fit: contain;
  }

  span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
}

:deep(.twc-detail-tabs) {
  width: 100%;
  min-width: 0;
  border-bottom: 1px solid var(--common-shadow-1);
}

:deep(.twc-detail-tabs .v-tab) {
  min-width: 64px;
  padding: 0 12px;
  font-family: var(--font-title);
  font-size: 12px;
  font-weight: normal;
  letter-spacing: 0;
  text-transform: none;
}

:deep(.twc-icon-tabs .v-tab) {
  min-width: 40px;
  padding: 0 8px;
}

.highlighted .twc-section-current span {
  position: relative;
}

.highlighted .twc-section-current span::after,
.highlighted :deep(.twc-icon-tabs .v-tab--selected)::before,
.highlighted :deep(.twc-icon-tabs .v-tab--selected .v-tab__slider)::after {
  position: absolute;
  animation: link-emphasis var(--motion-duration-slow) var(--motion-ease-decelerate);
  content: "";
  inset: 0;
  pointer-events: none;
}

.highlighted .twc-section-current span::after {
  overflow: hidden;
  color: var(--box-text-8);
  content: attr(data-name) / "";
  text-overflow: ellipsis;
}

html.default .highlighted .twc-section-current span::after {
  filter: brightness(0.65);
}

.highlighted :deep(.twc-icon-tabs .v-tab--selected)::before {
  border-radius: 4px 4px 0 0;
  background: color-mix(in srgb, var(--box-text-8) 12%, transparent);
}

.highlighted :deep(.twc-icon-tabs .v-tab--selected .v-tab__slider)::after {
  background: var(--box-text-8);
}

.highlighted :deep(.twc-icon-tabs .v-tab--selected img) {
  animation: link-tab-scale calc(var(--motion-duration-slow) * 2) var(--motion-ease-standard)
    var(--motion-duration-slow) 2;
}

.highlighted :deep(.v-window-item--active > div > span) {
  filter: contrast(1.2);
}

@keyframes link-emphasis {
  from {
    opacity: 0;
  }
}

@keyframes link-tab-scale {
  50% {
    transform: scale(1.06);
  }
}

@media (prefers-reduced-motion: reduce) {
  .highlighted .twc-section-current span::after,
  .highlighted :deep(.twc-icon-tabs .v-tab--selected)::before,
  .highlighted :deep(.twc-icon-tabs .v-tab--selected .v-tab__slider)::after,
  .highlighted :deep(.twc-icon-tabs .v-tab--selected img) {
    animation: none;
  }
}

.twc-text-window {
  min-height: 0;
}

.twc-text-window-item {
  display: flex;
  flex-direction: column;
  padding-right: 4px;
  row-gap: 8px;
}

.twc-text-talk {
  display: flex;
  flex-direction: column;
  row-gap: 4px;
}

.twc-text-heading {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 8px;
  white-space: normal;
}

.twc-text-story-heading {
  margin-bottom: 8px;
}

.twc-text-title {
  font-family: var(--font-title);
  font-size: 14px;
  font-weight: normal;
}

.twc-text-unlock {
  display: inline-flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
}

.twc-text-unlock-tag {
  display: inline-flex;
  align-items: center;
  padding: 0 4px;
  border-radius: 2px;
  background: var(--box-bg-2);
  color: var(--tgc-od-red);
  column-gap: 2px;
  font-size: 10px;
  line-height: 16px;

  i {
    width: 8px !important;
    height: 8px !important;
    font-size: 10px !important;
  }
}

.twc-text-talk-content {
  font-size: 12px;
  line-height: 18px;
  white-space: pre-wrap;
  word-break: break-all;
}

.twc-text-content {
  font-size: 14px;
  line-height: 20px;
  white-space: pre-wrap;
  word-break: break-all;
}
</style>
