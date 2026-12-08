<template>
  <div class="gcg-battle">
    <section :aria-labelledby="challengeTitleId" class="gcg-panel">
      <div class="gcg-panel-heading">
        <h2 :id="challengeTitleId">胜冠之试</h2>
        <v-menu
          v-if="schedules.length > 0"
          v-model="scheduleMenuOpen"
          :closeOnContentClick="false"
          location="bottom end"
          offset="4"
        >
          <template #activator="{ props: menuProps }">
            <v-btn
              v-bind="menuProps"
              :aria-label="`选择期数，当前${selectedScheduleName}`"
              class="gcg-schedule-trigger"
              :title="selectedScheduleName"
              type="button"
              variant="text"
            >
              <span class="gcg-schedule-label">{{ selectedScheduleName }}</span>
              <v-icon aria-hidden="true" icon="mdi-chevron-down" size="18" />
            </v-btn>
          </template>
          <v-list aria-label="胜冠之试期数" class="gcg-schedule-menu" role="menu">
            <div class="gcg-schedule-columns">
              <div aria-label="年份" class="gcg-schedule-years" role="group">
                <button
                  v-for="yearGroup in scheduleMenuGroups.years"
                  :key="yearGroup.year"
                  :aria-current="yearGroup.year === activeScheduleYear ? 'true' : undefined"
                  :class="{ 'is-selected': yearGroup.year === activeScheduleYear }"
                  class="gcg-schedule-year"
                  role="menuitem"
                  type="button"
                  @click="scheduleMenuYear = yearGroup.year"
                >
                  <span>{{ yearGroup.year }}年</span>
                </button>
                <p v-if="scheduleMenuGroups.years.length === 0" class="gcg-schedule-empty">
                  暂无年份
                </p>
              </div>

              <div aria-label="月份" class="gcg-schedule-months" role="group">
                <template v-if="activeScheduleYearGroup">
                  <div
                    v-for="monthGroup in activeScheduleYearGroup.months"
                    :key="monthGroup.month"
                    class="gcg-schedule-month-row"
                  >
                    <span class="gcg-schedule-month-label">{{ monthGroup.month }}月</span>
                    <div class="gcg-schedule-periods">
                      <button
                        v-for="period in monthGroup.periods"
                        :key="period.schedule.id"
                        :aria-label="period.schedule.name"
                        :aria-checked="period.schedule.id === selectedScheduleId"
                        :class="{
                          'is-selected': period.schedule.id === selectedScheduleId,
                          'is-upper': period.half === '上',
                          'is-lower': period.half === '下',
                        }"
                        class="gcg-schedule-period"
                        role="menuitemradio"
                        type="button"
                        @click="selectSchedule(period.schedule.id)"
                      >
                        <span>{{ period.half }}</span>
                      </button>
                    </div>
                  </div>
                </template>

                <div v-if="scheduleMenuGroups.otherSchedules.length" class="gcg-schedule-other">
                  <span class="gcg-schedule-menu-heading">其他期数</span>
                  <button
                    v-for="schedule in scheduleMenuGroups.otherSchedules"
                    :key="schedule.id"
                    :aria-checked="schedule.id === selectedScheduleId"
                    :class="{ 'is-selected': schedule.id === selectedScheduleId }"
                    class="gcg-schedule-other-option"
                    role="menuitemradio"
                    type="button"
                    @click="selectSchedule(schedule.id)"
                  >
                    <span>{{ schedule.name }}</span>
                    <v-icon
                      :class="{
                        'is-visible': schedule.id === selectedScheduleId,
                      }"
                      aria-hidden="true"
                      class="gcg-schedule-check"
                      icon="mdi-check"
                      size="16"
                    />
                  </button>
                </div>

                <p
                  v-if="!activeScheduleYearGroup && scheduleMenuGroups.otherSchedules.length === 0"
                  class="gcg-schedule-empty"
                >
                  暂无可用期数
                </p>
              </div>
            </div>
          </v-list>
        </v-menu>
      </div>

      <div ref="challengeContent" class="gcg-panel-content">
        <p v-if="scheduleLoading" class="gcg-status" role="status">正在加载挑战期数…</p>
        <div v-else-if="scheduleError" class="gcg-feedback" role="alert">
          <p>{{ scheduleError }}</p>
          <v-btn size="small" type="button" variant="outlined" @click="loadSchedules">重试</v-btn>
        </div>
        <p v-else-if="schedules.length === 0" class="gcg-empty">暂无挑战期数</p>
        <template v-else>
          <p v-if="challengeLoading" class="gcg-status" role="status">正在加载挑战记录…</p>
          <div v-else-if="challengeError" class="gcg-feedback" role="alert">
            <p>{{ challengeError }}</p>
            <v-btn size="small" type="button" variant="outlined" @click="retryChallenge">
              重试
            </v-btn>
          </div>
          <template v-else-if="challenge">
            <div class="gcg-challenge-summary">
              <div class="gcg-win-summary">
                <span class="gcg-summary-label">当期最佳记录</span>
                <strong>{{ challenge.basic?.win_cnt ?? 0 }} 胜</strong>
              </div>
              <img
                v-if="challenge.basic?.medal"
                :src="challenge.basic.medal"
                alt="当期试炼奖章"
                class="gcg-medal"
              />
            </div>

            <div class="gcg-subsection">
              <h3>荣誉角色</h3>
              <div v-if="challenge.honor_character?.length" class="gcg-honor-list">
                <div
                  v-for="(character, index) in challenge.honor_character"
                  :key="`${character.card_icon}-${index}`"
                  class="gcg-honor"
                >
                  <img
                    :alt="character.name ?? character.card_name ?? '荣誉角色'"
                    :src="character.card_icon"
                  />
                  <span v-if="character.name ?? character.card_name">
                    {{ character.name ?? character.card_name }}
                  </span>
                </div>
              </div>
              <p v-else class="gcg-empty">暂无荣誉角色</p>
            </div>

            <div class="gcg-subsection">
              <h3>使用牌组</h3>
              <GcgDecks
                :account
                :cookie
                :decks="challenge.deck_list ?? []"
                :scheduleId="selectedScheduleId"
              />
            </div>
          </template>
        </template>
      </div>
    </section>

    <section :aria-labelledby="matchTitleId" class="gcg-panel">
      <div class="gcg-panel-heading">
        <div class="gcg-match-heading">
          <h2 :id="matchTitleId">对局回放</h2>
          <v-btn-toggle
            v-model="matchTab"
            aria-label="对局回放类别"
            class="gcg-match-toggle"
            color="var(--tgc-od-blue)"
            density="compact"
            divided
            mandatory
            role="group"
            variant="outlined"
          >
            <v-btn
              v-for="option in matchTabOptions"
              :key="option.value"
              :aria-label="option.label"
              :aria-pressed="matchTab === option.value"
              :title="option.label"
              :value="option.value"
              type="button"
            >
              <span>{{ option.label }}</span>
            </v-btn>
          </v-btn-toggle>
        </div>
        <p v-if="activeMatches.length">完整回放可在游戏内查看</p>
      </div>
      <div ref="matchContent" class="gcg-panel-content">
        <p v-if="matchLoading" class="gcg-status" role="status">正在加载对局记录…</p>
        <div v-else-if="matchError" class="gcg-feedback" role="alert">
          <p>{{ matchError }}</p>
          <v-btn size="small" type="button" variant="outlined" @click="loadMatches">重试</v-btn>
        </div>
        <div v-else-if="activeMatches.length" class="gcg-match-list">
          <article
            v-for="(match, index) in activeMatches"
            :key="`${formatMatchTime(match)}-${index}`"
            class="gcg-match"
          >
            <div class="gcg-match-side">
              <div class="gcg-match-avatars">
                <img
                  v-for="(avatar, avatarIndex) in match.self.linups?.slice(0, 3)"
                  :key="`${avatar}-${avatarIndex}`"
                  :src="avatar"
                  alt=""
                  loading="lazy"
                />
                <span v-if="hasOverflow(match.self)" class="gcg-overflow">+</span>
              </div>
              <span class="gcg-match-name">{{ match.self.name }}</span>
            </div>
            <div class="gcg-match-result">
              <span :class="match.is_win ? 'is-win' : 'is-loss'">
                {{ match.is_win ? "胜利" : "失败" }}
              </span>
              <small>{{ match.match_type }}</small>
              <time>{{ formatMatchTime(match) }}</time>
            </div>
            <div class="gcg-match-side gcg-match-side--opponent">
              <div class="gcg-match-avatars">
                <img
                  v-for="(avatar, avatarIndex) in match.opposite.linups?.slice(0, 3)"
                  :key="`${avatar}-${avatarIndex}`"
                  :src="avatar"
                  alt=""
                  loading="lazy"
                />
                <span v-if="hasOverflow(match.opposite)" class="gcg-overflow">+</span>
              </div>
              <span class="gcg-match-name">{{ match.opposite.name }}</span>
            </div>
          </article>
        </div>
        <p v-else class="gcg-empty">暂无{{ activeMatchTabLabel }}记录</p>
      </div>
    </section>
  </div>
</template>

<script lang="ts" setup>
import GcgDecks from "@comp/userGcg/gcg-decks.vue";
import recordReq from "@req/recordReq.js";
import TGHttps from "@utils/network/TGHttps.js";
import { computed, nextTick, onMounted, ref, shallowRef, useId, useTemplateRef, watch } from "vue";

/** 七圣召唤战绩所用账号。 @since Beta v0.14.2 */
type GcgBattleProps = {
  account: TGApp.Sqlite.Account.Game;
  cookie: TGApp.App.Account.Cookie;
};

/** 胜冠之试期数半段。 @since Beta v0.14.2 */
type ScheduleHalf = "上" | "下";

/** 解析后的胜冠之试期数名称。 @since Beta v0.14.2 */
type ParsedScheduleName = { year: number; month: number; half: ScheduleHalf };

/** 胜冠之试期数项。 @since Beta v0.14.2 */
type SchedulePeriod = {
  schedule: TGApp.Game.Gcg.Schedule;
  half: ScheduleHalf;
};

/** 胜冠之试期数月份分组。 @since Beta v0.14.2 */
type ScheduleMonthGroup = { month: number; periods: Array<SchedulePeriod> };

/** 胜冠之试期数年份分组。 @since Beta v0.14.2 */
type ScheduleYearGroup = { year: number; months: Array<ScheduleMonthGroup> };

/** 胜冠之试期数菜单分组。 @since Beta v0.14.2 */
type ScheduleMenuGroups = {
  years: Array<ScheduleYearGroup>;
  otherSchedules: Array<TGApp.Game.Gcg.Schedule>;
};

/** 对局回放分类。 @since Beta v0.14.2 */
type MatchTab = "recent" | "favourite";

const { account, cookie } = defineProps<GcgBattleProps>();
const challengeTitleId = useId();
const matchTitleId = useId();
const challengeContent = useTemplateRef<HTMLElement>("challengeContent");
const matchContent = useTemplateRef<HTMLElement>("matchContent");

const schedules = shallowRef<Array<TGApp.Game.Gcg.Schedule>>([]);
const selectedScheduleId = ref<string | number>();
const scheduleMenuOpen = ref<boolean>(false);
const scheduleMenuYear = ref<number>();
const selectedSchedule = computed<TGApp.Game.Gcg.Schedule | undefined>(() =>
  schedules.value.find(({ id }) => id === selectedScheduleId.value),
);
const selectedScheduleName = computed<string>(() => selectedSchedule.value?.name ?? "选择期数");
const selectedScheduleYear = computed<number | undefined>(() => {
  const parsed = selectedSchedule.value
    ? parseScheduleName(selectedSchedule.value.name)
    : undefined;
  return parsed?.year;
});
const scheduleMenuGroups = computed<ScheduleMenuGroups>(() => {
  const yearGroups = new Map<number, ScheduleYearGroup>();
  const otherSchedules: Array<TGApp.Game.Gcg.Schedule> = [];

  for (const schedule of schedules.value) {
    const parsed = parseScheduleName(schedule.name);
    if (!parsed) {
      otherSchedules.push(schedule);
      continue;
    }

    let yearGroup = yearGroups.get(parsed.year);
    if (!yearGroup) {
      yearGroup = { year: parsed.year, months: [] };
      yearGroups.set(parsed.year, yearGroup);
    }

    let monthGroup = yearGroup.months.find(({ month }) => month === parsed.month);
    if (!monthGroup) {
      monthGroup = { month: parsed.month, periods: [] };
      yearGroup.months.push(monthGroup);
    }
    monthGroup.periods.push({ schedule, half: parsed.half });
  }

  const years = [...yearGroups.values()].sort((first, second) => second.year - first.year);
  for (const yearGroup of years) {
    yearGroup.months.sort((first, second) => second.month - first.month);
    for (const monthGroup of yearGroup.months) {
      monthGroup.periods.sort(
        (first, second) => (first.half === "上" ? 0 : 1) - (second.half === "上" ? 0 : 1),
      );
    }
  }
  return { years, otherSchedules };
});
const activeScheduleYear = computed<number | undefined>(
  () =>
    scheduleMenuGroups.value.years.find(({ year }) => year === scheduleMenuYear.value)?.year ??
    scheduleMenuGroups.value.years[0]?.year,
);
const activeScheduleYearGroup = computed<ScheduleYearGroup | undefined>(() =>
  scheduleMenuGroups.value.years.find(({ year }) => year === activeScheduleYear.value),
);
const challenge = shallowRef<TGApp.Game.Gcg.Challenge>();
const matches = shallowRef<TGApp.Game.Gcg.Matches>();
const scheduleLoading = ref<boolean>(false);
const challengeLoading = ref<boolean>(false);
const matchLoading = ref<boolean>(false);
const scheduleError = ref<string>();
const challengeError = ref<string>();
const matchError = ref<string>();
const matchTabOptions = <const>[
  { value: "recent", label: "最近对局" },
  { value: "favourite", label: "收藏对局" },
];
const matchTab = ref<MatchTab>("recent");
const activeMatches = computed<Array<TGApp.Game.Gcg.Match>>(() =>
  matchTab.value === "recent"
    ? (matches.value?.recent_matches ?? [])
    : (matches.value?.favourite_matches ?? []),
);
const activeMatchTabLabel = computed<string>(
  () => matchTabOptions.find(({ value }) => value === matchTab.value)?.label ?? "对局",
);
let scheduleRequestId = 0;
let challengeRequestId = 0;
let matchRequestId = 0;

watch(selectedScheduleId, async (scheduleId) => {
  if (scheduleId !== undefined) void loadChallenge(scheduleId);
  await nextTick();
  challengeContent.value?.scrollTo({ behavior: "auto", top: 0 });
});

watch(scheduleMenuOpen, (isOpen) => {
  if (isOpen) {
    scheduleMenuYear.value = selectedScheduleYear.value ?? scheduleMenuGroups.value.years[0]?.year;
  }
});

watch(matchTab, async () => {
  await nextTick();
  matchContent.value?.scrollTo({ behavior: "auto", top: 0 });
});

onMounted(() => {
  void loadSchedules();
  void loadMatches();
});

async function loadSchedules(): Promise<void> {
  const requestId = ++scheduleRequestId;
  const previousScheduleId = selectedScheduleId.value;
  challengeRequestId++;
  scheduleLoading.value = true;
  scheduleError.value = undefined;
  challenge.value = undefined;
  schedules.value = [];
  selectedScheduleId.value = undefined;
  try {
    const scheduleList =
      (await recordReq.gcg(cookie, account, "challenge/schedule")).schedule_list ?? [];
    if (requestId !== scheduleRequestId) return;
    schedules.value = scheduleList;
    selectedScheduleId.value = schedules.value[0]?.id;
    if (selectedScheduleId.value !== undefined && selectedScheduleId.value === previousScheduleId) {
      void loadChallenge(selectedScheduleId.value);
    }
  } catch (error) {
    if (requestId !== scheduleRequestId) return;
    scheduleError.value = `获取挑战期数失败：${TGHttps.getErrMsg(error)}`;
  } finally {
    if (requestId === scheduleRequestId) scheduleLoading.value = false;
  }
}

async function loadChallenge(scheduleId: string | number): Promise<void> {
  const requestId = ++challengeRequestId;
  challengeLoading.value = true;
  challengeError.value = undefined;
  challenge.value = undefined;
  try {
    const response = await recordReq.gcg(cookie, account, "challenge/record", {
      schedule_id: scheduleId,
    });
    if (requestId !== challengeRequestId) return;
    challenge.value = response;
  } catch (error) {
    if (requestId !== challengeRequestId) return;
    challengeError.value = `获取挑战记录失败：${TGHttps.getErrMsg(error)}`;
  } finally {
    if (requestId === challengeRequestId) challengeLoading.value = false;
  }
}

async function retryChallenge(): Promise<void> {
  if (selectedScheduleId.value === undefined) return;
  await loadChallenge(selectedScheduleId.value);
}

function selectSchedule(scheduleId: string | number): void {
  selectedScheduleId.value = scheduleId;
  scheduleMenuOpen.value = false;
}

async function loadMatches(): Promise<void> {
  const requestId = ++matchRequestId;
  matchLoading.value = true;
  matchError.value = undefined;
  matches.value = undefined;
  try {
    const response = await recordReq.gcg(cookie, account, "matchList");
    if (requestId !== matchRequestId) return;
    matches.value = response;
  } catch (error) {
    if (requestId !== matchRequestId) return;
    matchError.value = `获取对局记录失败：${TGHttps.getErrMsg(error)}`;
  } finally {
    if (requestId === matchRequestId) matchLoading.value = false;
  }
}

function hasOverflow(player: TGApp.Game.Gcg.MatchPlayer): boolean {
  return player.is_overflow === true || (player.linups?.length ?? 0) > 3;
}

function formatMatchTime(match: TGApp.Game.Gcg.Match): string {
  const time = match.match_time;
  const pad = (value: number): string => value.toString().padStart(2, "0");
  return `${time.year}-${pad(time.month)}-${pad(time.day)} ${pad(time.hour)}:${pad(time.minute)}`;
}

/** 解析胜冠之试期数名称。 @since Beta v0.14.2 */
function parseScheduleName(name: string): ParsedScheduleName | undefined {
  const match = /^(\d{2}|\d{4})年(1[0-2]|0?[1-9])月([上下])$/.exec(name.trim());
  if (!match) return undefined;
  return {
    year: match[1].length === 2 ? 2000 + Number(match[1]) : Number(match[1]),
    month: Number(match[2]),
    half: match[3] === "上" ? "上" : "下",
  };
}
</script>

<style lang="scss" scoped>
.gcg-battle {
  display: grid;
  overflow: hidden;
  min-width: 0;
  height: 100%;
  min-height: 0;
  gap: 16px;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  grid-template-rows: minmax(0, 1fr);
}

.gcg-panel {
  display: flex;
  overflow: hidden;
  min-width: 0;
  height: 100%;
  min-height: 0;
  flex-direction: column;
  padding: 16px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 8px;
  background: var(--box-bg-1);
  box-shadow: 0 2px 8px var(--common-shadow-1);
  gap: 16px;
}

.gcg-panel-heading {
  display: flex;
  min-width: 0;
  flex-shrink: 0;
  align-items: flex-start;
  justify-content: space-between;
  background: var(--box-bg-1);
  gap: 16px;

  h2 {
    margin: 0;
    color: var(--common-text-title);
    font-family: var(--font-title);
    font-size: 20px;
    font-weight: normal;
  }

  p {
    margin: 0;
    color: var(--box-text-2);
    font-size: 12px;
  }
}

.gcg-panel-content {
  display: flex;
  overflow: auto;
  min-width: 0;
  min-height: 0;
  flex: 1 1 auto;
  flex-direction: column;
  gap: 16px;
  scrollbar-gutter: stable;

  > * {
    flex-shrink: 0;
  }
}

.gcg-match-heading {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;
}

.gcg-match-toggle.v-btn-toggle {
  height: 32px;
  min-height: 32px;
  flex-shrink: 0;
  border-radius: 4px;

  :deep(.v-btn) {
    min-width: 72px;
    height: 100%;
    padding-inline: 10px;
  }

  :deep(.v-btn__content) {
    color: var(--app-page-content);
  }

  :deep(.v-btn--active .v-btn__content) {
    color: var(--common-text-title);
    font-weight: 600;
  }
}

.gcg-schedule-trigger {
  display: flex;
  width: fit-content;
  min-width: 0;
  max-width: 240px;
  height: 36px;
  flex: 0 1 auto;
  align-items: center;
  justify-content: space-between;
  padding: 0 8px 0 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 4px;
  background: var(--box-bg-2);
  color: var(--box-text-1);
  font-size: 13px;
  gap: 8px;
  text-transform: none;

  &:hover {
    border-color: var(--common-shadow-2);
  }

  &:focus-visible {
    border-color: var(--common-text-title);
    box-shadow: 0 0 0 1px var(--common-text-title);
  }

  :deep(.v-btn__content) {
    min-width: 0;
    justify-content: space-between;
    gap: 8px;
  }
}

.gcg-schedule-label {
  overflow: hidden;
  min-width: 0;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.gcg-schedule-menu {
  overflow: hidden;
  width: 264px;
  min-width: 264px;
  max-width: 264px;
  padding: 8px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 12px;
  background: var(--app-page-bg);
}

.gcg-schedule-columns {
  display: grid;
  min-width: 0;
  gap: 12px;
  grid-template-columns: 84px minmax(0, 1fr);
}

.gcg-schedule-years,
.gcg-schedule-months {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 4px;
}

.gcg-schedule-months {
  padding-left: 12px;
  border-left: 1px solid var(--common-shadow-1);
  gap: 0;
}

.gcg-schedule-menu-heading {
  padding: 4px 0;
  color: var(--box-text-2);
  font-size: 12px;
  font-weight: 600;
}

.gcg-schedule-year,
.gcg-schedule-period,
.gcg-schedule-other-option {
  display: flex;
  width: 100%;
  min-width: 0;
  min-height: 32px;
  align-items: center;
  justify-content: space-between;
  padding: 4px 8px;
  border: 1px solid transparent;
  border-radius: 4px;
  background: transparent;
  color: var(--box-text-1);
  cursor: pointer;
  font: inherit;
  font-size: 14px;
  gap: 4px;
  text-align: start;

  &:hover {
    background: color-mix(in srgb, var(--box-text-1) 6%, var(--app-page-bg));
  }

  &:focus-visible {
    outline: 2px solid var(--common-text-title);
    outline-offset: -2px;
  }

  span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  :deep(.v-icon) {
    flex: 0 0 auto;
  }
}

.gcg-schedule-year {
  height: 32px;
  min-height: 32px;
  justify-content: space-between;
  padding: 4px 6px 4px 8px;
  border-left-width: 2px;
  white-space: nowrap;

  &.is-selected {
    border-left-color: var(--common-text-title);
    color: var(--common-text-title);
    font-weight: 600;
  }
}

.gcg-schedule-month-row {
  display: grid;
  min-width: 0;
  min-height: 32px;
  align-items: center;
  gap: 8px;
  grid-template-columns: 32px minmax(0, 1fr);
}

.gcg-schedule-month-label {
  --gcg-month-label-text: color-mix(in srgb, var(--app-page-content) 70%, var(--app-page-bg));

  width: 32px;
  min-width: 32px;
  color: var(--gcg-month-label-text);
  font-size: 14px;
  text-align: end;
}

.gcg-schedule-periods {
  display: grid;
  min-width: 0;
  gap: 4px;
  grid-template-columns: repeat(2, 40px);
}

.gcg-schedule-period {
  width: 40px;
  min-width: 40px;
  max-width: 40px;
  height: 28px;
  min-height: 28px;
  justify-content: center;
  padding: 2px 4px;
  font-size: 14px;
  gap: 0;

  &.is-upper {
    grid-column: 1;
  }

  &.is-lower {
    grid-column: 2;
  }

  &.is-selected {
    border-color: var(--common-text-title);
    background: color-mix(in srgb, var(--common-text-title) 8%, var(--app-page-bg));
    color: var(--common-text-title);
    font-weight: 600;
  }
}

.gcg-schedule-other {
  display: flex;
  min-width: 0;
  flex-direction: column;
  padding-top: 4px;
  border-top: 1px solid var(--common-shadow-1);
  margin-top: 4px;
  gap: 4px;
}

.gcg-schedule-other-option {
  justify-content: space-between;

  &.is-selected {
    border-color: var(--common-text-title);
    background: color-mix(in srgb, var(--common-text-title) 8%, var(--app-page-bg));
    color: var(--common-text-title);
    font-weight: 600;
  }
}

.gcg-schedule-check {
  visibility: hidden;

  &.is-visible {
    visibility: visible;
  }
}

.gcg-schedule-empty {
  padding: 4px 8px;
  margin: 0;
  color: var(--box-text-2);
  font-size: 12px;
}

.gcg-status,
.gcg-empty {
  margin: 0;
  color: var(--box-text-2);
  text-align: center;
}

.gcg-feedback {
  display: flex;
  min-width: 0;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 12px;

  p {
    min-width: 0;
    margin: 0;
    color: var(--box-text-1);
    overflow-wrap: anywhere;
  }
}

.gcg-challenge-summary {
  display: flex;
  min-width: 0;
  min-height: 72px;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  padding: 12px 16px;
  border-radius: 8px;
  background: var(--box-bg-2);
  gap: 8px 16px;
}

.gcg-win-summary {
  display: flex;
  flex-direction: column;
  gap: 4px;

  strong {
    color: var(--common-text-title);
    font-family: var(--font-title);
    font-size: 24px;
    font-weight: normal;
  }
}

.gcg-summary-label {
  color: var(--box-text-2);
  font-size: 12px;
}

.gcg-medal {
  width: 64px;
  height: 64px;
  object-fit: contain;
}

.gcg-subsection {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 12px;

  h3 {
    margin: 0;
    font-size: 16px;
  }
}

.gcg-honor-list {
  display: flex;
  min-width: 0;
  flex-wrap: wrap;
  gap: 12px;
}

.gcg-honor {
  display: flex;
  width: 72px;
  box-sizing: border-box;
  flex-direction: column;
  align-items: center;
  padding: 8px 6px 6px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: color-mix(in srgb, var(--box-bg-2) 72%, var(--box-bg-1));
  color: var(--box-text-1);
  font-size: 11px;
  gap: 4px;
  text-align: center;

  img {
    width: 56px;
    height: 56px;
    border-radius: 50%;
    object-fit: cover;
  }

  span {
    width: 100%;
    min-height: 16px;
    line-height: 16px;
    overflow-wrap: anywhere;
  }
}

.gcg-match-list {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 8px;
}

.gcg-match {
  display: grid;
  min-width: 0;
  min-height: 112px;
  align-items: center;
  padding: 12px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 8px;
  background: var(--box-bg-4);
  gap: 8px;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
}

.gcg-match-side {
  display: flex;
  min-width: 0;
  flex-direction: column;
  align-items: flex-start;
  gap: 4px;

  &--opponent {
    align-items: flex-end;
    text-align: right;
  }
}

.gcg-match-avatars {
  display: flex;
  min-width: 0;
  max-width: 100%;
  flex-wrap: wrap;
  align-items: center;

  img,
  .gcg-overflow {
    width: 28px;
    height: 28px;
    border: 1px solid var(--common-shadow-2);
    border-radius: 50%;
    margin-right: -4px;
    background: var(--box-bg-1);
    object-fit: cover;
  }

  .gcg-overflow {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--box-text-1);
    font-size: 12px;
  }
}

.gcg-match-side--opponent .gcg-match-avatars {
  flex-direction: row-reverse;

  img,
  .gcg-overflow {
    margin-right: 0;
    margin-left: -4px;
  }
}

.gcg-match-name {
  overflow: hidden;
  width: 100%;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.gcg-match-result {
  --gcg-win-border: color-mix(in srgb, var(--tgc-od-green) 36%, var(--box-bg-2));
  --gcg-win-bg: color-mix(in srgb, var(--tgc-od-green) 12%, var(--box-bg-2));
  --gcg-win-text: color-mix(in srgb, var(--tgc-od-green) 50%, var(--box-text-1));
  --gcg-loss-border: color-mix(in srgb, var(--tgc-od-red) 36%, var(--box-bg-2));
  --gcg-loss-bg: color-mix(in srgb, var(--tgc-od-red) 12%, var(--box-bg-2));
  --gcg-loss-text: color-mix(in srgb, var(--tgc-od-red) 50%, var(--box-text-1));

  display: flex;
  min-width: 70px;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  text-align: center;

  span {
    display: inline-flex;
    width: 48px;
    height: 24px;
    box-sizing: border-box;
    align-items: center;
    justify-content: center;
    border: 1px solid transparent;
    border-radius: 4px;
    font-family: var(--font-title);
    font-size: 14px;
    font-weight: normal;
    line-height: 20px;
  }

  .is-win {
    border-color: var(--gcg-win-border);
    background: var(--gcg-win-bg);
    color: var(--gcg-win-text);
  }

  .is-loss {
    border-color: var(--gcg-loss-border);
    background: var(--gcg-loss-bg);
    color: var(--gcg-loss-text);
  }

  small,
  time {
    color: var(--box-text-2);
    font-size: 12px;
    line-height: 16px;
    white-space: nowrap;
  }
}

@media (width <= 800px) {
  .gcg-panel-heading {
    flex-direction: column;
  }
}
</style>
