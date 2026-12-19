<!-- 米游币获取/消耗记录浮窗 -->
<template>
  <TopOverlay
    v-model="visible"
    :showShare="false"
    :titleId
    blurVal="4px"
    class="tus-mr-overlay"
    closeAriaLabel="关闭米游币记录"
    contentMaxHeight="none"
    panelWidth="540px"
    topOffset="64px"
  >
    <template #icon>
      <div class="tus-mr-icon-wrap">
        <img alt="" class="tus-mr-coin-icon" src="/UI/app/miyou-coin.webp" />
        <span :class="isCost ? 'cost' : 'gain'" class="tus-mr-icon-badge">
          <v-icon size="11">{{ isCost ? "mdi-arrow-down-bold" : "mdi-arrow-up-bold" }}</v-icon>
        </span>
      </div>
    </template>
    <template #header>
      <div class="tus-mr-heading">
        <h2 :id="titleId" class="tus-mr-title">米游币记录</h2>
        <span v-if="recordList.length > 0" class="tus-mr-count">
          已加载 {{ recordList.length }} 条
        </span>
      </div>
      <div class="tus-mr-toolbar">
        <v-btn-toggle
          v-model="isCost"
          :divided="false"
          :mandatory="true"
          aria-label="记录类型"
          class="tus-mr-switch"
          color="var(--tgc-od-blue)"
          density="compact"
          variant="outlined"
        >
          <v-btn :value="false" size="small">获取</v-btn>
          <v-btn :value="true" size="small">消耗</v-btn>
        </v-btn-toggle>
        <v-btn
          :loading="loadState"
          aria-label="刷新米游币记录"
          icon="mdi-refresh"
          size="small"
          title="刷新"
          variant="tonal"
          @click="tryRefresh()"
        />
      </div>
    </template>
    <div ref="listRef" class="tus-mr-content">
      <div v-if="recordList.length === 0 && !loadState" class="tus-mr-empty">暂无记录</div>
      <div
        v-for="(item, idx) in recordList"
        :key="idx"
        :class="isCost ? 'cost' : 'gain'"
        class="tus-mr-item"
      >
        <v-icon
          :class="isCost ? 'cost' : 'gain'"
          :icon="isCost ? 'mdi-arrow-down' : 'mdi-arrow-up'"
          class="tus-mr-item-icon"
          size="18"
        />
        <div class="tus-mr-item-body">
          <div class="tus-mr-item-main">
            <span :title="item.title" class="tus-mr-item-title">{{ item.title }}</span>
            <span :class="isCost ? 'cost' : 'gain'" class="tus-mr-item-num">
              <span>{{ isCost ? "-" : "+" }}{{ item.num }}</span>
              <img alt="米游币" src="/UI/app/miyou-coin.webp" />
            </span>
          </div>
          <div class="tus-mr-item-meta">
            <span class="tus-mr-item-type">{{ item.type_name }}</span>
            <span
              :title="fmtUtil.dateTime(Number(item.order_time) * 1000)"
              class="tus-mr-item-time"
            >
              <v-icon size="12">mdi-clock-outline</v-icon>
              {{ fmtUtil.nearTime(Number(item.order_time)) }}
            </span>
          </div>
        </div>
      </div>
      <button v-if="hasMore" class="tus-mr-more" type="button" @click="loadMore()">
        <v-progress-circular
          v-if="loadState"
          :size="16"
          :width="2"
          color="var(--tgc-od-blue)"
          indeterminate
          tag="span"
        />
        <span v-else>加载更多</span>
      </button>
    </div>
  </TopOverlay>
</template>
<script lang="ts" setup>
import TopOverlay from "@comp/app/top-overlay.vue";
import showSnackbar from "@comp/func/snackbar.js";
import { useBoxReachBottom } from "@hooks/reachBottom.js";
import bbsReq from "@req/bbsReq.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { ref, shallowRef, useId, useTemplateRef, watch } from "vue";

/** 组件参数 */
type TusMoRecordProps = {
  /** 米社账号 */
  account: TGApp.App.Account.User | undefined;
};

const listEl = useTemplateRef<HTMLDivElement>("listRef");
const { isReachBottom } = useBoxReachBottom(listEl);

const visible = defineModel<boolean>();
const titleId = useId();
const props = defineProps<TusMoRecordProps>();

const loadState = ref<boolean>(false);
const isCost = ref<boolean>(false);
const lastTime = ref<string>("0");
const hasMore = ref<boolean>(true);
const recordList = shallowRef<Array<TGApp.BBS.Mission.MybRecItem>>([]);

watch(
  () => props.account,
  () => {
    recordList.value = [];
    lastTime.value = "0";
    hasMore.value = false;
  },
);
watch(
  () => isCost.value,
  () => {
    recordList.value = [];
    lastTime.value = "0";
    hasMore.value = false;
    if (props.account) void tryRefresh();
  },
);
watch(
  () => visible.value,
  async () => {
    if (visible.value) await tryRefresh();
  },
);
watch(
  () => isReachBottom.value,
  async () => {
    if (!isReachBottom.value) return;
    await loadMore();
  },
);

async function tryRefresh(): Promise<void> {
  if (!props.account) {
    showSnackbar.warn("未检测到当前账号数据");
    return;
  }
  loadState.value = true;
  recordList.value = [];
  lastTime.value = "0";
  hasMore.value = true;
  await fetchRecords(props.account.cookie);
  loadState.value = false;
}

async function fetchRecords(ck: TGApp.App.Account.Cookie): Promise<void> {
  try {
    const resp = await bbsReq.mybRecord(ck, isCost.value, lastTime.value);
    if (resp.retcode !== 0) {
      showSnackbar.error(`[${resp.retcode}] ${resp.message}`);
      return;
    }
    const list = resp.data.list;
    if (list.length > 0) {
      lastTime.value = list[list.length - 1].order_time;
      recordList.value = [...recordList.value, ...list];
    }
    hasMore.value = list.length === 20;
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await TGLogger.Error(`[米游币记录]获取记录异常：${errMsg}`);
    showSnackbar.error(`获取记录失败：${errMsg}`);
  }
}

async function loadMore(): Promise<void> {
  if (!props.account) return;
  if (!hasMore.value) {
    showSnackbar.warn("没有更多了");
    return;
  }
  loadState.value = true;
  await fetchRecords(props.account.cookie);
  loadState.value = false;
}
</script>
<style lang="scss" scoped>
.tus-mr-overlay {
  :deep(.tolp-icon) {
    overflow: visible;
    width: 36px;
    height: 36px;
  }
}

.tus-mr-icon-wrap {
  position: relative;
  display: flex;
  width: 36px;
  height: 36px;
  align-items: center;
  justify-content: center;
}

.tus-mr-coin-icon {
  width: 22px;
  height: 22px;
  object-fit: contain;
}

.tus-mr-icon-badge {
  position: absolute;
  right: -3px;
  bottom: -3px;
  display: flex;
  width: 16px;
  height: 16px;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--common-shadow-2);
  border-radius: 50%;
  background: var(--app-page-bg);

  &.gain {
    color: var(--tgc-od-green);
  }

  &.cost {
    color: var(--tgc-od-red);
  }
}

.tus-mr-heading {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.tus-mr-title {
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  line-height: 24px;
}

.tus-mr-count {
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
}

.tus-mr-toolbar {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 8px;
}

.tus-mr-switch {
  overflow: hidden;
  border-radius: 4px;
}

.tus-mr-content {
  position: relative;
  display: flex;
  width: 100%;
  max-height: 440px;
  box-sizing: border-box;
  flex-direction: column;
  padding-right: 4px;
  overflow-y: auto;
  row-gap: 8px;
}

.tus-mr-empty {
  display: flex;
  min-height: 120px;
  align-items: center;
  justify-content: center;
  border: 1px dashed var(--common-shadow-1);
  border-radius: 8px;
  color: var(--box-text-4);
  font-size: 13px;
}

.tus-mr-item {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  position: relative;
  display: flex;
  width: 100%;
  box-sizing: border-box;
  align-items: center;
  padding: 8px 12px 8px 8px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  border-left: 3px solid var(--common-shadow-1);
  background: var(--box-bg-1);
  color: var(--box-text-1);
  gap: 8px;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    border-color var(--motion-duration-fast) var(--motion-ease-standard);

  &.gain {
    border-left-color: var(--tgc-od-green);
  }

  &.cost {
    border-left-color: var(--tgc-od-red);
  }

  &:hover {
    background: var(--box-bg-2);
  }
}

.tus-mr-item-icon {
  flex-shrink: 0;

  &.gain {
    color: var(--tgc-od-green);
  }

  &.cost {
    color: var(--tgc-od-red);
  }
}

.tus-mr-item-body {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  row-gap: 4px;
}

.tus-mr-item-main {
  display: flex;
  min-width: 0;
  align-items: center;
  justify-content: space-between;
  column-gap: 8px;
}

.tus-mr-item-title {
  overflow: hidden;
  min-width: 0;
  flex: 1;
  font-size: 14px;
  line-height: 20px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tus-mr-item-num {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  column-gap: 4px;
  font-family: var(--font-title);
  font-size: 14px;
  font-weight: normal;
  line-height: 20px;

  img {
    width: 16px;
    height: 16px;
    flex-shrink: 0;
  }

  &.gain {
    color: var(--tgc-od-green);
  }

  &.cost {
    color: var(--tgc-od-red);
  }
}

.tus-mr-item-meta {
  display: flex;
  min-width: 0;
  align-items: center;
  justify-content: space-between;
  color: var(--box-text-4);
  column-gap: 8px;
  font-size: 12px;
  line-height: 16px;
}

.tus-mr-item-type {
  overflow: hidden;
  min-width: 0;
  max-width: 96px;
  padding: 2px 6px;
  border-radius: 4px;
  background: var(--box-bg-3);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tus-mr-item-time {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  column-gap: 4px;
  white-space: nowrap;
}

.tus-mr-more {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  position: relative;
  display: flex;
  width: 100%;
  height: 32px;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  padding: 4px 8px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--tgc-od-blue);
  cursor: pointer;
  font: inherit;
  font-size: 13px;
  transition: background-color var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    background: var(--box-bg-3);
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: -2px;
  }
}
</style>
