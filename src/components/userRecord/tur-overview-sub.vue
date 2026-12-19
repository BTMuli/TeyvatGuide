<template>
  <div class="tur-os-box">
    <div v-if="props.icon !== undefined" aria-hidden="true" class="tur-os-ghost-icon">
      <slot name="icon">
        <TMiImg :ori="true" :src="props.icon" alt="" />
      </slot>
    </div>
    <div class="tur-os-text">
      <div v-if="props.icon !== undefined" class="tur-os-icon">
        <slot name="icon">
          <TMiImg :ori="true" :src="props.icon" alt="icon" />
        </slot>
      </div>
      <slot name="val-text">{{ props.text }}</slot>
    </div>
    <div class="tur-os-label">
      <slot name="title">{{ props.title }}</slot>
    </div>
  </div>
</template>
<script lang="ts" setup>
import TMiImg from "@comp/app/t-mi-img.vue";

type TAOProps = { title: string; text: string | number | undefined; icon?: string | undefined };

const props = defineProps<TAOProps>();
</script>
<style lang="css" scoped>
.tur-os-box {
  position: relative;
  display: flex;
  overflow: hidden;
  width: 100%;
  height: auto;
  align-items: center;
  justify-content: center;
  padding: 8px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 4px;
  background: var(--box-bg-1);
}

.tur-os-ghost-icon {
  position: absolute;
  z-index: 1;
  top: 0;
  right: 0;
  bottom: 0;
  display: flex;
  align-items: center;
  filter: grayscale(0.6);
  opacity: 0.18;
  pointer-events: none;
}

.tur-os-ghost-icon img {
  width: auto;
  max-width: none;
  height: 100%;
  object-fit: contain;
  transform: translateX(25%);
}

.tur-os-label {
  position: absolute;
  z-index: 0;
  right: 2px;
  bottom: -2px;
  color: var(--box-text-4);
  font-family: var(--font-text);
  font-size: 10px;
}

.tur-os-text {
  position: relative;
  z-index: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--tgc-yellow-1);
  column-gap: 4px;
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  line-height: 24px;
}

.dark .tur-os-text {
  color: var(--tgc-yellow-1);
  text-shadow: none;
}

.tur-os-icon {
  position: relative;
  display: flex;
  width: 24px;
  height: 24px;
  align-items: center;
  justify-content: center;

  img {
    width: 100%;
    height: 100%;
  }
}
</style>
