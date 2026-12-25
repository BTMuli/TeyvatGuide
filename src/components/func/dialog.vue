<!-- Dialog 组件 -->
<template>
  <Transition name="func-dialog" @enter="focusInput" @after-leave="handleAfterLeave">
    <div v-show="show" class="dialog-overlay" @click.self.prevent="handleOuter">
      <div class="dialog-box">
        <div class="dialog-title">{{ data.title }}</div>
        <div v-show="data.text && data.mode === 'check'" :title="data.text" class="dialog-subtitle">
          {{ data.text }}
        </div>
        <div v-show="data.mode === 'input'" class="dialog-input">
          <div v-show="data.text" class="dialog-input-label">{{ data.text }}</div>
          <input
            ref="inputRef"
            v-model="inputDefault"
            :type="inputType"
            class="dialog-input-box"
            @keydown.enter="closeDialog(true)"
          />
        </div>
        <div class="dialog-btn-box">
          <button class="dialog-btn no-btn" type="button" @click="closeDialog(false)">
            <span aria-hidden="true">></span>
            <span>{{ data.cancelLabel }}</span>
          </button>
          <button class="dialog-btn ok-btn" type="button" @click="closeDialog(true)">
            <span aria-hidden="true">></span>
            <span>{{ data.confirmLabel }}</span>
          </button>
        </div>
        <button
          v-if="data.otcancel"
          aria-label="关闭弹窗"
          class="dialog-close-btn"
          title="关闭"
          type="button"
          @click="handleOuter"
        >
          <span aria-hidden="true" class="mdi mdi-close"></span>
        </button>
      </div>
    </div>
  </Transition>
</template>
<script lang="ts" setup>
import { ref, shallowRef, useTemplateRef } from "vue";

import type { DialogParams } from "./dialog.js";

/**
 * 关闭时记录操作和输入值，退场结束后再交给调用方。
 * @since Beta v0.14.4
 */
type DialogResult = { confirmed: boolean | undefined; input: string };

const data = shallowRef<DialogParams>({ mode: "check", title: "" });
const show = ref<boolean>(false);
const inputDefault = ref<string | number>("");
const inputEl = useTemplateRef<HTMLInputElement>("inputRef");
const inputType = ref<string>("text");

let resolveDialog: ((value: DialogResult) => void) | undefined;
let result: DialogResult | undefined;

function displayBox(params: DialogParams): Promise<DialogResult> {
  data.value = {
    mode: params.mode,
    title: params.title,
    text: params.text,
    otcancel: params.otcancel ?? true,
    confirmLabel: params.confirmLabel ?? "确认",
    cancelLabel: params.cancelLabel ?? "取消",
  };
  if (params.mode === "input") {
    inputDefault.value = params.input ?? "";
    inputType.value = params.type ?? "text";
  }
  return new Promise<DialogResult>((resolve) => {
    resolveDialog = resolve;
    show.value = true;
  });
}

function focusInput(): void {
  if (data.value.mode === "input") inputEl.value?.focus();
}

function handleOuter(): void {
  if (data.value.otcancel) closeDialog(undefined);
}

function closeDialog(confirmed: boolean | undefined): void {
  if (!show.value) return;
  result = { confirmed, input: String(inputDefault.value) };
  show.value = false;
}

function handleAfterLeave(): void {
  if (result) resolveDialog?.(result);
  resolveDialog = undefined;
  result = undefined;
  inputDefault.value = "";
  inputType.value = "text";
}

defineExpose({ displayBox });
</script>
<style lang="scss" scoped>
@use "./overlay-motion.scss" as motion;

.dialog-overlay {
  /* 颜色变量 */
  --dialog-title: var(--tgc-dark-7);
  --dialog-bg: var(--tgc-white-1);

  position: fixed;
  z-index: var(--tgi-dialog);
  top: 0;
  left: 0;
  display: flex;
  width: 100%;
  height: 100%;
  align-items: center;
  justify-content: center;
  -webkit-backdrop-filter: blur(10px);
  backdrop-filter: blur(10px);
}

/* 深色模式 */

.dark .dialog-overlay {
  --dialog-title: var(--tgc-white-1);
  --dialog-bg: var(--tgc-dark-7);
}

.dialog-box {
  position: relative;
  display: flex;
  min-width: 400px;
  max-width: 560px;
  min-height: 160px;
  max-height: 240px;
  flex-direction: column;
  align-items: center;
  justify-content: space-between;
  padding: 12px 16px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 12px;
  background: var(--dialog-bg);
  box-shadow: 0 8px 24px var(--common-shadow-t-4);
  color: var(--tgc-yellow-3);
  gap: 8px;
}

.dialog-title {
  width: 100%;
  padding-bottom: 6px;
  border-bottom: 1px solid var(--common-shadow-1);
  color: var(--dialog-title);
  font-family: var(--font-title);
  font-size: 20px;
  font-weight: normal;
  text-align: center;
}

.dialog-subtitle {
  overflow: hidden;
  width: 100%;
  font-family: var(--font-text);
  font-size: 16px;
  text-align: center;
  text-overflow: ellipsis;
  white-space: pre-wrap;
  word-break: break-all;
}

.dialog-input {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: center;
  font-family: var(--font-text);
  font-size: 16px;
  gap: 10px;
}

.dialog-input-box {
  width: 50%;
  height: 100%;
  padding: 5px;
  border: 1px solid var(--dialog-title);
  border-radius: 4px;
  background: inherit;
  color: var(--dialog-title);

  &:focus {
    border: 1px solid var(--tgc-yellow-3);
    outline: none;
  }
}

.dialog-btn-box {
  position: relative;
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: flex-end;
  margin-left: auto;
  column-gap: 12px;
}

.dialog-btn {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 4px 12px;
  border: unset;
  border-radius: 4px;
  background: unset;
  column-gap: 8px;
  cursor: pointer;
  font-size: 14px;
  transition: background-color var(--motion-duration-fast) var(--motion-ease-standard);

  span:first-child {
    font-weight: bold;
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

.dialog-close-btn {
  position: absolute;
  right: 50%;
  bottom: -40px;
  display: flex;
  width: 28px;
  height: 28px;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: 1px solid var(--common-shadow-2);
  border-radius: 50%;
  background: var(--dialog-bg);
  color: var(--tgc-yellow-3);
  cursor: pointer;
  font-size: 16px;
  line-height: 1;
  transform: translateX(50%);
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    transform var(--motion-duration-fast) var(--motion-ease-standard);
  user-select: none;

  &:hover {
    background: var(--box-bg-4);
    transform: translateX(50%) scale(1.06);
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

.no-btn {
  color: var(--tgc-od-white);

  &:hover {
    background: var(--common-shadow-1);
  }
}

.ok-btn {
  color: var(--box-text-1);

  &:hover {
    background: var(--common-shadow-2);
  }
}

@include motion.overlay("func-dialog", ".dialog-box");

@media (prefers-reduced-motion: reduce) {
  .dialog-btn,
  .dialog-close-btn {
    transition: none;
  }
}
</style>
