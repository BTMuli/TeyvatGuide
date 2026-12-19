<template>
  <TopOverlay
    ref="overlayRef"
    v-model="open"
    :closeDisabled="sharing"
    :showShare="false"
    :titleId
    closeAriaLabel="关闭更新说明"
    contentMaxHeight="none"
    panelMaxHeight="calc(100dvh - 48px)"
    panelWidth="640px"
    @after-leave="emits('afterLeave')"
  >
    <template #icon>
      <img alt="" class="tac-icon" src="/icon.webp" />
    </template>
    <template #header>
      <div class="tac-heading">
        <h2 :id="titleId" class="tac-title">TeyvatGuide 更新说明</h2>
        <nav v-if="visibleSections.length" aria-label="更新说明目录" class="tac-tags">
          <button
            v-for="section in visibleSections"
            :key="section.version"
            :aria-controls="section.id"
            class="tac-version-tag"
            type="button"
            @click="scrollToSection(section.id)"
          >
            {{ section.tag }}
          </button>
        </nav>
      </div>
      <v-btn
        aria-label="在线查看完整更新日志"
        class="tac-online"
        data-html2canvas-ignore="true"
        icon="mdi-open-in-new"
        title="在线查看完整更新日志"
        variant="text"
        @click="openOnlineChangelog"
      />
    </template>
    <template #actions>
      <v-btn
        :disabled="sharing"
        :loading="sharing"
        aria-label="保存更新说明分享图"
        density="comfortable"
        icon="mdi-share-variant"
        title="保存更新说明分享图"
        variant="text"
        @click="shareChangelog"
      />
      <v-btn
        :aria-label="sharing ? '正在生成分享图' : '关闭更新说明'"
        :disabled="sharing"
        density="comfortable"
        icon="mdi-close"
        title="关闭更新说明"
        variant="text"
        @click="open = false"
      />
    </template>
    <div class="tac-content">
      <section v-for="section in visibleSections" :key="section.version" class="tac-section">
        <h3 :id="section.id" class="tac-version">
          <a
            v-if="section.url !== undefined"
            :href="section.url"
            class="tac-version-link"
            rel="noopener noreferrer"
            target="_blank"
            @click.prevent="openMarkdownLink(section.url)"
          >
            <span class="tac-version-label">TeyvatGuide v{{ section.version }}</span>
          </a>
          <span v-else class="tac-version-label">TeyvatGuide v{{ section.version }}</span>
          <span v-if="section.date" class="tac-date">· {{ section.date }}</span>
        </h3>
        <ul class="tac-list">
          <li v-for="(entry, entryIndex) in section.entries" :key="entryIndex" class="tac-entry">
            <template v-for="(token, tokenIndex) in entry" :key="`${entryIndex}-${tokenIndex}`">
              <a
                v-if="token.href !== undefined"
                :href="token.href"
                rel="noopener noreferrer"
                target="_blank"
                @click.prevent="openMarkdownLink(token.href)"
              >
                <code v-if="token.code" :class="{ 'is-bold': token.bold }">{{ token.text }}</code>
                <strong v-else-if="token.bold">{{ token.text }}</strong>
                <span v-else>{{ token.text }}</span>
              </a>
              <code v-else-if="token.code" :class="{ 'is-bold': token.bold }">
                {{ token.text }}
              </code>
              <strong v-else-if="token.bold">{{ token.text }}</strong>
              <span v-else>{{ token.text }}</span>
            </template>
          </li>
        </ul>
      </section>
      <p v-if="visibleSections.length === 0" class="tac-empty" role="status">
        当前版本暂未提供更新说明，可在线查看完整日志。
      </p>
    </div>
  </TopOverlay>
</template>

<script lang="ts" setup>
import TopOverlay from "@comp/app/top-overlay.vue";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import { app } from "@tauri-apps/api";
import { openUrl } from "@tauri-apps/plugin-opener";
import { parseChangelog } from "@utils/app/TGChangelog.js";
import { generateShareImg } from "@utils/share/TGShare.js";
import { computed, ref, useId, useTemplateRef, watch } from "vue";

import changelogText from "../../../CHANGELOG.md?raw";
import pkgJson from "../../../package.json" with { type: "json" };

/**
 * 更新日志内联渲染 token。
 * @since Beta v0.14.2
 */
type ChangelogToken = {
  text: string;
  bold: boolean;
  code: boolean;
  href?: string;
};

const emits = defineEmits<{ afterLeave: [] }>();
const open = defineModel<boolean>({ required: true });
const titleId = useId();
const overlayRef = useTemplateRef<InstanceType<typeof TopOverlay>>("overlayRef");
const currentVersion = ref<string>("");
const sharing = ref<boolean>(false);
const sections = parseChangelog(changelogText);

/**
 * 已处理发布链接和行内格式的更新日志版本段。
 * @since Beta v0.14.3
 */
type FormattedSection = Omit<(typeof sections)[number], "entries"> & {
  id: string;
  tag: string;
  entries: Array<Array<ChangelogToken>>;
};

const visibleSections = computed<Array<FormattedSection>>(() => {
  const index = sections.findIndex((section) => section.version === currentVersion.value);
  if (index < 0) return [];
  const count = Math.max(1, Math.trunc(pkgJson.conf.cvc));
  return sections.slice(index, index + count).map((section) => ({
    ...section,
    id: `${titleId}-v${section.version}`,
    tag: section.date ? `v${section.version} · ${section.date}` : `v${section.version}`,
    url: section.url === undefined ? undefined : getSafeHttpUrl(section.url),
    entries: section.entries.map(formatEntry),
  }));
});

watch(
  open,
  (value) => {
    if (value) void loadCurrentVersion();
  },
  { immediate: true },
);

async function loadCurrentVersion(): Promise<void> {
  try {
    currentVersion.value = await app.getVersion();
  } catch {
    currentVersion.value = "";
  }
}

function scrollToSection(id: string): void {
  const content = overlayRef.value?.content;
  const heading = document.getElementById(id);
  if (!content || !heading || !content.contains(heading)) return;
  content.scrollTo({
    top: heading.offsetTop,
    behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth",
  });
}

function formatEntry(entry: string): Array<ChangelogToken> {
  return parseInline(entry, false);
}

function parseInline(source: string, bold: boolean): Array<ChangelogToken> {
  const tokens: Array<ChangelogToken> = [];
  const pattern = /\[([^\]]+)\]\(([^)\s]+)\)|\*\*([^*]+)\*\*|`([^`]+)`/g;
  let start = 0;
  let match: RegExpExecArray | null;
  while ((match = pattern.exec(source)) !== null) {
    if (match.index > start) {
      tokens.push({ text: source.slice(start, match.index), bold, code: false });
    }
    if (match[1] !== undefined && match[2] !== undefined) {
      const href = getSafeHttpUrl(match[2]);
      const linkTokens = parseInline(match[1], bold);
      tokens.push(...linkTokens.map((token) => (href === undefined ? token : { ...token, href })));
    } else if (match[3] !== undefined) {
      tokens.push(...parseInline(match[3], true));
    } else if (match[4] !== undefined) {
      tokens.push({ text: match[4], bold, code: true });
    }
    start = match.index + match[0].length;
  }
  if (start < source.length) tokens.push({ text: source.slice(start), bold, code: false });
  return tokens;
}

function getSafeHttpUrl(url: string): string | undefined {
  try {
    const parsed = new URL(url);
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return undefined;
    return parsed.href;
  } catch {
    return undefined;
  }
}

async function openMarkdownLink(url: string): Promise<void> {
  const safeUrl = getSafeHttpUrl(url);
  if (safeUrl === undefined) {
    showSnackbar.warn("此更新日志链接不可用");
    return;
  }
  try {
    await openUrl(safeUrl);
  } catch {
    showSnackbar.error("无法打开更新日志链接", 3000);
  }
}

async function openOnlineChangelog(): Promise<void> {
  await openMarkdownLink("https://app.btmuli.ink/docs/TeyvatGuide/changelogs.html");
}

async function shareChangelog(): Promise<void> {
  if (sharing.value) return;
  const panel = overlayRef.value?.panel;
  if (!(panel instanceof HTMLElement)) {
    showSnackbar.error("分享内容不存在");
    return;
  }

  sharing.value = true;
  let loadingStarted = false;
  let clone: HTMLElement | null = null;
  const version = currentVersion.value.replace(/[^\w.-]+/g, "_") || "changelog";
  try {
    await showLoading.start("正在生成分享图片", `TeyvatGuide_${version}`);
    loadingStarted = true;
    clone = createShareClone(panel);
    await generateShareImg(`TeyvatGuide_${version}`, clone, 1.5);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    showSnackbar.error(`生成分享图片失败：${message}`, 3000);
  } finally {
    clone?.remove();
    if (loadingStarted) await showLoading.end();
    sharing.value = false;
  }
}

function createShareClone(panel: HTMLElement): HTMLElement {
  const clone = panel.cloneNode(true);
  if (!(clone instanceof HTMLElement)) throw new Error("无法复制更新说明");
  const panelWidth = Math.ceil(panel.getBoundingClientRect().width || panel.offsetWidth);
  if (panelWidth <= 0) throw new Error("无法读取更新说明尺寸");
  clone.setAttribute("aria-hidden", "true");
  clone.setAttribute("inert", "");
  clone.style.position = "absolute";
  clone.style.top = "0";
  clone.style.left = "-100000px";
  clone.style.width = `${panelWidth}px`;
  clone.style.maxWidth = "none";
  clone.style.height = "auto";
  clone.style.maxHeight = "none";
  clone.style.overflow = "hidden";
  clone.style.boxSizing = "border-box";
  clone.querySelector<HTMLElement>(".tolp-actions")?.remove();
  clone.querySelector<HTMLElement>(".tac-online")?.remove();
  const content = clone.querySelector<HTMLElement>(".tolp-content");
  if (content !== null) {
    content.style.height = "auto";
    content.style.maxHeight = "none";
    content.style.overflow = "visible";
    content.style.flex = "none";
  }
  document.body.appendChild(clone);
  return clone;
}
</script>

<style lang="scss" scoped>
.tac-icon {
  width: 32px;
  height: 32px;
  border-radius: 8px;
  object-fit: contain;
}

.tac-heading {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
}

.tac-tags {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  line-height: 18px;
}

.tac-version-tag {
  flex-shrink: 0;
  padding: 0 6px;
  border: 1px solid var(--tac-code-border);
  border-radius: 4px;
  background: var(--tac-accent-soft);
  color: var(--tac-accent);
  cursor: pointer;
  font-size: 12px;
  font-weight: 600;
  line-height: inherit;
  white-space: nowrap;

  &:hover {
    border-color: var(--tac-underline);
    color: var(--tac-accent-hover);
  }

  &:focus-visible {
    outline: 2px solid var(--tac-accent);
    outline-offset: 1px;
  }
}

.tac-title {
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 20px;
  font-weight: normal;
  line-height: 26px;
  white-space: nowrap;
}

.tac-heading,
.tac-content {
  --tac-accent: #84602b;
  --tac-accent-hover: #67471b;
  --tac-accent-soft: rgb(165 123 60 / 10%);
  --tac-code-border: #84602b24;
  --tac-underline: #84602b66;
  --tac-text-1: #28323d;
  --tac-text-2: #596572;
}

.tac-content {
  position: relative;
  display: flex;
  min-height: 180px;
  flex-direction: column;
  flex-shrink: 0;
  color: var(--tac-text-2);
  font-size: 14px;
  gap: 12px;
  line-height: 22px;
  overflow-wrap: anywhere;
}

.tac-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.tac-section + .tac-section {
  padding-top: 12px;
  border-top: 1px solid var(--tac-code-border);
}

.tac-online {
  flex-shrink: 0;
}

html.dark .tac-heading,
html.dark .tac-content {
  --tac-accent: #ddbd85;
  --tac-accent-hover: #f1dfbd;
  --tac-accent-soft: rgb(221 189 133 / 10%);
  --tac-code-border: #ddbd8524;
  --tac-underline: #ddbd8566;
  --tac-text-1: #f5f1e9;
  --tac-text-2: #bac3cf;
}

.tac-version {
  display: flex;
  max-width: 100%;
  flex-wrap: wrap;
  align-items: baseline;
  margin: 0;
  color: var(--tac-text-1);
  font-size: 14px;
  font-weight: 600;
  gap: 4px;
  line-height: 20px;
}

.tac-version-label {
  overflow: hidden;
  min-width: 0;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tac-version-link {
  display: inline-flex;
  min-width: 0;
  max-width: 100%;
  color: var(--tac-accent);
  text-decoration: none;

  &:hover {
    color: var(--tac-accent-hover);
    text-decoration: none;
  }
}

.tac-date {
  color: var(--tac-text-2);
  font-size: 12px;
  font-weight: 400;
  line-height: 20px;
  white-space: nowrap;
}

.tac-list {
  display: flex;
  flex-direction: column;
  margin: 0;
  gap: 4px;
  list-style: disc;
  padding-inline-start: 20px;
}

.tac-list li::marker {
  color: var(--tac-accent);
}

.tac-entry {
  line-height: inherit;

  code {
    padding: 2px 5px;
    border: 1px solid var(--tac-code-border);
    border-radius: 4px;
    background: var(--tac-accent-soft);
    color: var(--tac-accent);
    font-family: var(--font-text);
    font-size: 0.875em;
    font-weight: normal;

    &.is-bold {
      font-weight: bold;
    }
  }

  a {
    color: var(--tac-accent);
    text-decoration: underline;
    text-decoration-color: var(--tac-underline);
    text-underline-offset: 4px;
    transition:
      color 0.25s,
      text-decoration-color 0.25s;

    &:hover {
      color: var(--tac-accent-hover);
      text-decoration-color: var(--tac-accent-hover);
    }

    code {
      color: var(--tac-accent);
    }

    &:hover code {
      color: var(--tac-accent-hover);
    }
  }

  strong {
    color: var(--tac-text-1);
    font-weight: 600;
  }
}

.tac-empty {
  margin: auto 0;
  color: var(--tac-text-2);
  line-height: 20px;
  text-align: center;
}
</style>
