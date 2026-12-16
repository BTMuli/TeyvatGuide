<!-- 养成计算-可折叠材料分类 -->
<template>
  <section class="ucmg-group">
    <button
      :id="triggerId"
      :aria-controls="contentId"
      :aria-expanded="expanded"
      class="ucmg-toggle"
      type="button"
      @click="emits('toggle')"
    >
      <span class="ucmg-title">
        <v-icon :icon="expanded ? 'mdi-chevron-down' : 'mdi-chevron-right'" size="18" />
        <strong>{{ label }}</strong>
      </span>
      <span class="ucmg-meta">{{ materials.length }} 种 · {{ missingCount }} 种不足</span>
    </button>
    <div
      v-show="expanded"
      :id="contentId"
      :aria-labelledby="triggerId"
      class="ucmg-content"
      role="region"
    >
      <div class="ucmg-list">
        <UcMaterialReq
          v-for="material in materials"
          :key="material.id"
          :material
          @select="emits('select', material)"
        />
      </div>
    </div>
  </section>
</template>

<script lang="ts" setup>
import UcMaterialReq from "@comp/userCalc/uc-material-req.vue";
import { useId } from "vue";

/**
 * 材料分类分组属性。
 * @since Beta v0.14.2
 */
type UcMaterialGroupProps = {
  expanded: boolean;
  label: string;
  materials: ReadonlyArray<TGApp.App.UserCalc.ResultMaterial>;
  missingCount: number;
};

/**
 * 材料分类分组事件。
 * @since Beta v0.14.2
 */
type UcMaterialGroupEmits = {
  select: [material: TGApp.App.UserCalc.ResultMaterial];
  toggle: [];
};

const { expanded, label, materials, missingCount } = defineProps<UcMaterialGroupProps>();
const emits = defineEmits<UcMaterialGroupEmits>();
const groupId = useId();
const triggerId = `${groupId}-trigger`;
const contentId = `${groupId}-content`;
</script>

<style lang="scss" scoped>
.ucmg-group {
  overflow: hidden;
  border: 1px solid var(--common-shadow-1);
  border-radius: 4px;
}

.ucmg-toggle {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
  padding: 8px 12px;
  border: 0;
  background: var(--common-shadow-t-1);
  color: var(--box-text-1);
  cursor: pointer;
  font: inherit;
  gap: 12px;
  text-align: left;

  &:hover {
    background: var(--common-shadow-t-2);
  }

  &:focus-visible {
    outline: 2px solid var(--tgc-od-blue);
    outline-offset: -2px;
  }
}

.ucmg-title {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;

  strong {
    overflow: hidden;
    color: var(--common-text-title);
    font-size: 14px;
    font-weight: 600;
    line-height: 20px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
}

.ucmg-meta {
  flex-shrink: 0;
  color: var(--common-text-sub);
  font-size: 12px;
  line-height: 16px;
  white-space: nowrap;
}

.ucmg-content {
  padding: 8px;
  border-top: 1px solid var(--common-shadow-1);
  background: var(--app-page-bg);
}

.ucmg-list {
  display: grid;
  align-content: start;
  gap: 8px;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}

@media (width <= 720px) {
  .ucmg-list {
    grid-template-columns: 1fr;
  }
}
</style>
