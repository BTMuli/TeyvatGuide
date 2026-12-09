<template>
  <section aria-label="远程目录浏览" class="webdav-directory">
    <div class="webdav-directory-toolbar">
      <div class="webdav-directory-actions">
        <button
          :class="{ 'is-selected': props.selected }"
          :disabled="!canSelectDirectory"
          class="webdav-directory-select"
          type="button"
          @click="selectDirectory"
        >
          <v-icon aria-hidden="true" icon="mdi-folder-check-outline" size="18" />
          <span>{{ props.selected ? "已选中" : "选用此目录" }}</span>
        </button>
        <span class="webdav-directory-count">{{ directoryCount }}</span>
      </div>

      <div class="webdav-directory-navigation">
        <button
          :disabled="interactionLocked || isRoot"
          aria-label="上级目录"
          class="webdav-directory-icon-button"
          type="button"
          @click="browseParentDirectory"
        >
          <v-icon aria-hidden="true" icon="mdi-arrow-up" size="20" />
        </button>
        <nav aria-label="当前浏览目录" class="webdav-directory-breadcrumbs">
          <ol>
            <li>
              <button
                :aria-current="isRoot ? 'location' : undefined"
                :disabled="interactionLocked || isRoot"
                type="button"
                @click="browseDirectory('')"
              >
                根目录
              </button>
            </li>
            <li v-for="item in breadcrumbs" :key="item.path">
              <v-icon aria-hidden="true" icon="mdi-chevron-right" size="16" />
              <button
                :aria-current="item.path === normalizedPath ? 'location' : undefined"
                :disabled="interactionLocked || item.path === normalizedPath"
                :title="item.name"
                type="button"
                @click="browseDirectory(item.path)"
              >
                {{ item.name }}
              </button>
            </li>
          </ol>
        </nav>
        <button
          :disabled="interactionLocked"
          aria-label="刷新当前目录"
          class="webdav-directory-icon-button"
          type="button"
          @click="refreshDirectory"
        >
          <v-icon aria-hidden="true" icon="mdi-refresh" size="20" />
        </button>
      </div>
    </div>

    <div :aria-busy="props.loading" class="webdav-directory-content">
      <div v-if="props.loading" class="webdav-directory-status" role="status">
        <v-progress-circular indeterminate size="24" />
        <p>正在加载远程目录…</p>
      </div>
      <p v-else-if="props.error !== ''" class="webdav-directory-status is-error" role="alert">
        {{ props.error }}
      </p>
      <p v-else-if="props.directories === null" class="webdav-directory-status" role="status">
        暂无目录内容
      </p>
      <p v-else-if="props.directories.length === 0" class="webdav-directory-status" role="status">
        此目录下没有子文件夹。
      </p>
      <ul v-else class="webdav-directory-grid" role="list">
        <li
          v-for="name in props.directories"
          :key="name"
          :aria-disabled="interactionLocked ? 'true' : undefined"
          :class="{ 'is-disabled': interactionLocked }"
          class="webdav-directory-tile"
          @click="browseChildDirectory(name)"
        >
          <v-icon aria-hidden="true" icon="mdi-folder-outline" size="20" />
          <button
            :disabled="interactionLocked"
            :title="name"
            class="webdav-directory-tile-name"
            type="button"
            @click.stop="browseChildDirectory(name)"
          >
            {{ name }}
          </button>
        </li>
      </ul>
    </div>
  </section>
</template>

<script lang="ts" setup>
import { computed } from "vue";

/**
 * WebDAV 目录浏览器参数。
 * @since Beta v0.14.2
 */
type TcoWebdavDirectoryProps = {
  /** 是否有其他同步操作正在进行。 */
  busy: boolean;
  /** 是否正在加载当前目录。 */
  loading: boolean;
  /** 当前浏览路径，根目录为空字符串。 */
  path: string;
  /** 当前目录下的子目录；尚未加载时为空。 */
  directories: Array<string> | null;
  /** 当前目录加载错误。 */
  error: string;
  /** 当前浏览目录是否已被选用。 */
  selected: boolean;
};

/**
 * WebDAV 目录浏览器事件。
 * @since Beta v0.14.2
 */
type TcoWebdavDirectoryEmits = {
  /** 浏览指定的目录路径。 */
  browse: [path: string];
  /** 选用当前浏览目录。 */
  select: [];
};

const props = defineProps<TcoWebdavDirectoryProps>();
const emits = defineEmits<TcoWebdavDirectoryEmits>();

const normalizedPath = computed<string>(() => normalizePath(props.path));
const isRoot = computed<boolean>(() => normalizedPath.value === "");
const interactionLocked = computed<boolean>(() => props.busy || props.loading);
const canSelectDirectory = computed<boolean>(
  () =>
    !interactionLocked.value && props.directories !== null && props.error === "" && !props.selected,
);
const breadcrumbs = computed<Array<{ name: string; path: string }>>(() => {
  const segments = normalizedPath.value.split("/").filter((segment) => segment !== "");
  return segments.map((name, index) => ({
    name,
    path: segments.slice(0, index + 1).join("/"),
  }));
});
const directoryCount = computed<string>(() => {
  if (props.directories === null) return props.loading ? "正在读取…" : "—";
  return `${props.directories.length} 个文件夹`;
});

function normalizePath(path: string): string {
  return path.replace(/^\/+|\/+$/g, "");
}

function browseDirectory(path: string): void {
  if (interactionLocked.value) return;
  emits("browse", normalizePath(path));
}

function browseChildDirectory(name: string): void {
  if (interactionLocked.value) return;
  const segments = [normalizedPath.value, name].filter((segment) => segment !== "");
  browseDirectory(segments.join("/"));
}

function browseParentDirectory(): void {
  if (interactionLocked.value) return;
  const segments = normalizedPath.value.split("/").filter((segment) => segment !== "");
  segments.pop();
  browseDirectory(segments.join("/"));
}

function refreshDirectory(): void {
  browseDirectory(normalizedPath.value);
}

function selectDirectory(): void {
  if (!canSelectDirectory.value) return;
  emits("select");
}
</script>

<style lang="scss" scoped>
.webdav-directory {
  display: flex;
  min-width: 0;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  color: var(--box-text-2);
  gap: 12px;
}

.webdav-directory-toolbar {
  display: flex;
  flex-shrink: 0;
  flex-wrap: wrap;
  align-items: center;
  padding-block-end: 12px;
  border-bottom: 1px solid var(--common-shadow-1);
  gap: 8px;
}

.webdav-directory-actions,
.webdav-directory-navigation {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;
}

.webdav-directory-actions {
  flex-wrap: wrap;
}

.webdav-directory-select,
.webdav-directory-icon-button,
.webdav-directory-breadcrumbs button,
.webdav-directory-tile-name {
  appearance: none;
  border: 0;
  font: inherit;
}

.webdav-directory-select {
  display: inline-flex;
  min-height: 32px;
  align-items: center;
  padding: 6px 12px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 4px;
  background: var(--box-bg-2);
  color: var(--box-text-2);
  cursor: pointer;
  gap: 8px;
  line-height: 20px;

  &:hover:not(:disabled) {
    background: var(--box-bg-3);
  }

  &:focus-visible {
    outline: 2px solid var(--tgc-od-orange);
    outline-offset: 2px;
  }

  &:disabled {
    cursor: default;
    opacity: 0.6;
  }

  &.is-selected {
    color: var(--box-text-3);
  }
}

.webdav-directory-count {
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
}

.webdav-directory-navigation {
  flex: 1 1 240px;
  gap: 4px;
}

.webdav-directory-icon-button {
  display: inline-flex;
  width: 32px;
  height: 32px;
  flex: 0 0 auto;
  align-items: center;
  justify-content: center;
  padding: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--box-text-2);
  cursor: pointer;

  &:hover:not(:disabled) {
    background: var(--box-bg-2);
  }

  &:focus-visible {
    outline: 2px solid var(--tgc-od-orange);
    outline-offset: 0;
  }

  &:disabled {
    cursor: default;
    opacity: 0.6;
  }
}

.webdav-directory-breadcrumbs {
  min-width: 0;
  flex: 1;
  overflow: hidden;

  ol {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    padding: 0;
    margin: 0;
    gap: 4px;
    list-style: none;
  }

  li {
    display: flex;
    min-width: 0;
    align-items: center;
    gap: 4px;
  }

  button {
    overflow: hidden;
    max-width: min(180px, 28vw);
    padding: 4px;
    border-radius: 4px;
    background: transparent;
    color: var(--box-text-2);
    cursor: pointer;
    font-size: 12px;
    line-height: 16px;
    text-overflow: ellipsis;
    white-space: nowrap;

    &:hover:not(:disabled) {
      background: var(--box-bg-2);
    }

    &:focus-visible {
      outline: 2px solid var(--tgc-od-orange);
      outline-offset: 0;
    }

    &:disabled {
      cursor: default;
    }

    &[aria-current="location"] {
      color: var(--common-text-title);
    }
  }
}

.webdav-directory-content {
  --webdav-directory-row-gap: 8px;
  --webdav-directory-row-height: 40px;
  display: flex;
  box-sizing: border-box;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  padding: 12px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 8px;
  overflow-x: hidden;
  overflow-y: auto;
}

.webdav-directory-status {
  display: flex;
  min-height: 0;
  flex: 1 1 auto;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 16px;
  margin: 0;
  color: var(--box-text-4);
  gap: 8px;
  line-height: 20px;
  overflow-wrap: anywhere;
  text-align: center;

  &.is-error {
    color: var(--box-text-5);
  }
}

.webdav-directory-grid {
  display: flex;
  min-width: 0;
  flex: 0 0 auto;
  flex-wrap: wrap;
  align-content: flex-start;
  padding: 0;
  margin: 0;
  gap: var(--webdav-directory-row-gap);
  list-style: none;
}

.webdav-directory-tile {
  display: flex;
  width: max-content;
  max-width: 100%;
  height: var(--webdav-directory-row-height);
  flex: 0 0 auto;
  align-items: center;
  box-sizing: border-box;
  padding-inline: 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 4px;
  background: var(--box-bg-1);
  color: var(--box-text-2);
  cursor: pointer;
  gap: 8px;

  &:hover:not(.is-disabled) {
    background: var(--box-bg-2);
  }

  &.is-disabled {
    cursor: default;
    opacity: 0.6;
  }
}

.webdav-directory-tile-name {
  min-width: 0;
  max-width: 100%;
  flex: 0 1 auto;
  overflow: hidden;
  padding: 0;
  background: transparent;
  color: inherit;
  cursor: pointer;
  line-height: 20px;
  text-overflow: ellipsis;
  text-align: center;
  white-space: nowrap;

  &:focus-visible {
    border-radius: 4px;
    outline: 2px solid var(--tgc-od-orange);
    outline-offset: 2px;
  }

  &:disabled {
    cursor: default;
  }
}
</style>
