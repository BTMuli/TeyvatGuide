<!-- 高难挑战记录的行内文本与内置词条 -->
<template>
  <span>
    <template v-for="(group, idx) in groups" :key="idx">
      <button
        v-if="group.termId !== undefined"
        class="t-safe-challenge-term"
        type="button"
        @click.stop="showTerm(group.termId)"
      >
        <span v-for="(part, partIdx) in group.parts" :key="partIdx" :style="{ color: part.color }">
          {{ part.text }}
        </span>
      </button>
      <template v-else>
        <template v-for="(part, partIdx) in group.parts" :key="partIdx">
          <span
            v-if="part.color !== undefined"
            :style="{ color: part.color }"
            class="t-safe-challenge-color"
          >
            {{ part.text }}
          </span>
          <template v-else>{{ part.text }}</template>
        </template>
      </template>
    </template>
  </span>
</template>
<script lang="ts" setup>
import showHyperLink from "@comp/func/hyperlink.js";
import type { SafeChallengeTextGroup } from "@utils/sync/safeChallengeText.js";
import { parseSafeChallengeTerms } from "@utils/sync/safeChallengeText.js";
import { computed } from "vue";

import { WikiHyperLinkData } from "@/data/modules/app/hyperlink.js";

const { text } = defineProps<{ text: string }>();
const groups = computed<Array<SafeChallengeTextGroup>>(() =>
  parseSafeChallengeTerms(text, (id) => getTerm(id) !== undefined),
);

function getTerm(id: string): TGApp.App.HyperLink.HyperLinkItem | undefined {
  // 内置词条使用 N 前缀；其他类型不能仅凭相同编号匹配词典。
  const key = id.toUpperCase();
  return WikiHyperLinkData.find((term) => `N${term.id}` === key);
}

async function showTerm(id: string): Promise<void> {
  const term = getTerm(id);
  if (term !== undefined) await showHyperLink({ id, name: term.name, desc: term.desc });
}
</script>
<style lang="scss" scoped>
.t-safe-challenge-term {
  max-width: 100%;
  padding: 0;
  border: 0;
  background: none;
  color: inherit;
  cursor: pointer;
  filter: var(--gs-filter);
  font: inherit;
  text-align: inherit;
  text-decoration: underline;
  white-space: inherit;
}
</style>
