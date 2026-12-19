<!-- 极验验证组件 -->
<template>
  <transition name="func-geetest-outer">
    <div v-show="show || showOuter" class="geetest-overlay" @click.self.prevent>
      <transition name="func-geetest-inner">
        <div v-show="showInner" class="geetest-box">
          <div class="geetest-top">
            <div class="geetest-title">请完成如下极验测试</div>
          </div>
          <div id="verify" class="geetest-mid">
            <div id="geetest" ref="geetestRef"></div>
          </div>
        </div>
      </transition>
    </div>
  </transition>
</template>
<script lang="ts" setup>
import { onWatcherCleanup, ref, useTemplateRef, watch } from "vue";

const show = ref<boolean>(false);
const showOuter = ref<boolean>(false);
const showInner = ref<boolean>(false);

const geetestEl = useTemplateRef<HTMLDivElement>("geetestRef");

watch(
  () => show.value,
  async () => {
    let timer: ReturnType<typeof setTimeout> | undefined = undefined;
    onWatcherCleanup(() => {
      if (timer !== undefined) clearTimeout(timer);
    });
    const delay = (ms: number): Promise<void> =>
      new Promise<void>((resolve) => {
        timer = setTimeout(resolve, ms);
      });
    if (show.value) {
      showOuter.value = true;
      await delay(100);
      showInner.value = true;
      return;
    }
    await delay(100);
    showInner.value = false;
    await delay(300);
    showOuter.value = false;
  },
);

declare function initGeetest(
  params: TGApp.BBS.Geetest.InitGeetestParams,
  callback: (captchaObj: TGApp.BBS.Geetest.GeetestCaptcha) => void,
): void;

declare function initGeetest4(
  params: TGApp.BBS.Geetest.InitGeetest4Params,
  callback: (captchaObj: TGApp.BBS.Geetest.GeetestCaptcha) => void,
): void;

async function displayBox(
  props: TGApp.BBS.Geetest.CreateRes,
  raw?: TGApp.BBS.CaptchaLogin.CaptchaAigis,
): Promise<TGApp.BBS.Geetest.GeetestVerifyRes | false> {
  if ("challenge" in props) {
    return await new Promise<TGApp.BBS.Geetest.GeetestVerifyRes | false>((resolve) => {
      console.log("initGeetest", props);
      initGeetest(
        {
          gt: props.gt,
          challenge: props.challenge,
          offline: false,
          new_captcha: true,
          product: "custom",
          area: "#verify",
          width: "250px",
          https: true,
        },
        (captchaObj: TGApp.BBS.Geetest.GeetestCaptcha) => {
          if (geetestEl.value === null) return;
          geetestEl.value.innerHTML = "";
          captchaObj.appendTo("#geetest");
          captchaObj.onReady(() => (show.value = true));
          captchaObj.onClose(() => {
            const validate = captchaObj.getValidate();
            show.value = false;
            if (!validate) resolve(false);
            resolve(validate);
          });
        },
      );
    });
  }
  return await new Promise<TGApp.BBS.Geetest.GeetestVerifyRes | false>((resolve) => {
    console.log("initGeetest4", props, raw);
    initGeetest4(
      {
        captchaId: props.gt,
        riskType: props.risk_type,
        product: "popup",
        nextWidth: "250px",
        lang: "zho",
        userInfo: JSON.stringify({ session_id: raw?.session_id }),
        https: true,
        protocol: "https",
      },
      (captchaObj: TGApp.BBS.Geetest.GeetestCaptcha) => {
        if (geetestEl.value === null) return;
        geetestEl.value.innerHTML = "";
        captchaObj.appendTo("#geetest");
        captchaObj.onReady(() => (show.value = true));
        captchaObj.onClose(() => {
          show.value = false;
          resolve(false);
        });
        captchaObj.onSuccess(() => {
          const validate = captchaObj.getValidate();
          show.value = false;
          if (!validate) resolve(false);
          resolve(validate);
        });
      },
    );
  });
}

defineExpose({ displayBox });
</script>
<style lang="scss" scoped>
.func-geetest-outer-enter-active {
  transition: opacity var(--motion-duration-normal) var(--motion-ease-decelerate);
}

.func-geetest-outer-leave-active {
  transition: opacity var(--motion-duration-fast) var(--motion-ease-accelerate);
}

.func-geetest-inner-enter-active {
  transition:
    opacity var(--motion-duration-normal) var(--motion-ease-decelerate),
    transform var(--motion-duration-normal) var(--motion-ease-decelerate);
}

.func-geetest-inner-leave-active {
  transition:
    opacity var(--motion-duration-fast) var(--motion-ease-accelerate),
    transform var(--motion-duration-fast) var(--motion-ease-accelerate);
}

.func-geetest-inner-enter-from {
  opacity: 0;
  transform: translateY(8px) scale(0.96);
}

.func-geetest-inner-enter-to,
.func-geetest-inner-leave-from {
  opacity: 1;
  transform: translateY(0) scale(1);
}

.func-geetest-outer-enter-to,
.func-geetest-outer-leave-from {
  opacity: 1;
}

.func-geetest-outer-enter-from,
.func-geetest-outer-leave-to {
  opacity: 0;
}

.func-geetest-inner-leave-to {
  opacity: 0;
  transform: translateY(4px) scale(0.97);
}

.geetest-overlay {
  position: fixed;
  z-index: var(--tgi-geetest);
  top: 0;
  left: 0;
  display: flex;
  width: 100%;
  height: 100%;
  align-items: center;
  justify-content: center;
  backdrop-filter: blur(20px);
  background: #00000080;
}

.geetest-box {
  display: flex;
  flex-direction: column;
  padding: 12px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 12px;
  background-color: var(--box-bg-1);
  box-shadow: 0 8px 24px var(--common-shadow-t-4);
  color: var(--app-page-content);
  gap: 12px;
}

.geetest-top {
  padding-bottom: 6px;
  border-bottom: 1px solid var(--common-shadow-2);
  font-family: var(--font-title);
  font-weight: normal;
  text-align: center;
}

.geetest-title {
  color: var(--common-text-title);
  font-size: 20px;
}

.geetest-mid {
  display: flex;
  width: 100%;
  align-items: flex-start;
  justify-content: center;
  padding: 12px;
  border-radius: 8px;
  background: var(--box-bg-2);
}

#verify {
  width: 256px;
  height: 320px;
}

@media (prefers-reduced-motion: reduce) {
  .func-geetest-outer-enter-active,
  .func-geetest-outer-leave-active,
  .func-geetest-inner-enter-active,
  .func-geetest-inner-leave-active {
    transition: none;
  }

  .func-geetest-inner-enter-from,
  .func-geetest-inner-leave-to {
    transform: none;
  }
}
</style>
