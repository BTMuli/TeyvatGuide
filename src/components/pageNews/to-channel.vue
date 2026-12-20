<template>
  <TopOverlay
    v-model="visible"
    :showShare="false"
    :titleId
    class="toc-overlay"
    closeAriaLabel="关闭切换频道"
    panelWidth="560px"
  >
    <template #header>
      <h2 :id="titleId" class="toc-title">切换频道</h2>
    </template>
    <div class="toc-list">
      <button
        v-for="item in channelList"
        :key="item.gid"
        :aria-current="props.gid === item.gid.toString() ? 'page' : undefined"
        :aria-label="`切换到${item.title}频道`"
        :class="{ active: props.gid === item.gid.toString() }"
        class="toc-list-item"
        type="button"
        @click="toChannel(item)"
      >
        <img :src="item.icon" alt="" />
        <span class="toc-list-title">{{ item.title }}</span>
        <span class="toc-list-id">GID:{{ item.gid }}</span>
      </button>
    </div>
  </TopOverlay>
</template>
<script lang="ts" setup>
import TopOverlay from "@comp/app/top-overlay.vue";
import showSnackbar from "@comp/func/snackbar.js";
import bbsEnum from "@enum/bbs.js";
import useAppStore from "@store/app.js";
import useBBSStore from "@store/bbs.js";
import useCommunityBrowsingStore from "@store/communityBrowsing.js";
import { resolveNewsType } from "@utils/bbs/newsType.js";
import { storeToRefs } from "pinia";
import { onMounted, shallowRef, useId } from "vue";
import { useRouter } from "vue-router";

type ChannelItem = { icon: string; title: string; gid: number };
type ToChannelProps = { gid?: string; curType?: string };

const bbsStore = useBBSStore();
const browsingStore = useCommunityBrowsingStore();
const { recentNewsType } = storeToRefs(useAppStore());
const { gameList } = storeToRefs(bbsStore);
const router = useRouter();
const titleId = useId();
const channelList = shallowRef<Array<ChannelItem>>();
const props = defineProps<ToChannelProps>();
const visible = defineModel<boolean>({ default: false });

onMounted(async () => {
  if (gameList.value.length === 0) await bbsStore.refreshGameList();
  channelList.value = gameList.value.map((i) => ({ icon: i.app_icon, title: i.name, gid: i.id }));
});

async function toChannel(item: ChannelItem): Promise<void> {
  if (props.gid === item.gid.toString()) {
    showSnackbar.warn("当前已经在该频道");
    return;
  }
  visible.value = false;
  browsingStore.recentGid = item.gid;
  const validType =
    resolveNewsType(props.curType) ??
    resolveNewsType(recentNewsType.value) ??
    bbsEnum.post.newsType.NOTICE;
  await router.push({
    name: "资讯",
    params: { gid: String(item.gid), type: String(validType) },
    query: {},
  });
}
</script>
<style lang="scss" scoped>
.toc-overlay {
  :deep(.tolp-header) {
    padding: 6px 10px 6px 16px;
  }

  :deep(.tolp-actions .v-btn) {
    width: 28px;
    height: 28px;
  }
}

.toc-title {
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 16px;
  font-weight: normal;
  line-height: 22px;
}

.toc-list {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.toc-list-item {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  position: relative;
  display: flex;
  min-width: 156px;
  box-sizing: border-box;
  flex: 1 1 calc(33.333% - 8px);
  align-items: center;
  justify-content: flex-start;
  padding: 8px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
  color: var(--box-text-1);
  column-gap: 10px;
  cursor: pointer;
  font: inherit;
  text-align: left;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    border-color var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    border-color: var(--common-shadow-2);
    background: var(--box-bg-2);
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }

  &.active {
    border-color: var(--common-text-title);
    background: var(--box-bg-2);
  }

  img {
    width: 40px;
    height: 40px;
    flex-shrink: 0;
    border-radius: 8px;
    object-fit: cover;
  }
}

.toc-list-title {
  overflow: hidden;
  min-width: 0;
  flex: 1;
  color: var(--box-text-1);
  font-family: var(--font-title);
  font-size: 15px;
  font-weight: normal;
  line-height: 20px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.toc-list-id {
  position: absolute;
  right: 6px;
  bottom: 3px;
  color: var(--box-text-4);
  font-size: 9px;
  line-height: 12px;
  opacity: 0.4;
}
</style>
