<!-- 极验验证组件 -->
<template>
  <Transition name="func-geetest" @before-enter="handleBeforeEnter" @after-leave="handleAfterLeave">
    <div v-show="show" class="geetest-overlay" @click.self.prevent>
      <div class="geetest-box">
        <div class="geetest-top">
          <div class="geetest-title">请完成如下极验测试</div>
        </div>
        <div id="verify" class="geetest-mid">
          <div id="geetest" ref="geetestRef"></div>
        </div>
      </div>
    </div>
  </Transition>
</template>
<script lang="ts" setup>
import { ref, useTemplateRef } from "vue";

const show = ref<boolean>(false);
const geetestEl = useTemplateRef<HTMLDivElement>("geetestRef");
let hasRendered = false;
let resolveLeave: (() => void) | undefined;

function handleBeforeEnter(): void {
  hasRendered = true;
}

function handleAfterLeave(): void {
  hasRendered = false;
  resolveLeave?.();
  resolveLeave = undefined;
}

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
  let finished = false;
  try {
    const result = await new Promise<TGApp.BBS.Geetest.GeetestVerifyRes | false>(
      (resolve, reject) => {
        function attach(captcha: TGApp.BBS.Geetest.GeetestCaptcha): void {
          if (finished) return;
          if (!geetestEl.value) {
            finished = true;
            resolve(false);
            return;
          }

          function finish(verify: boolean): void {
            if (finished) return;
            finished = true;
            try {
              resolve(verify ? captcha.getValidate() : false);
            } catch (error) {
              reject(error);
            }
          }

          geetestEl.value.replaceChildren();
          captcha.appendTo("#geetest");
          captcha.onReady(() => {
            if (!finished) show.value = true;
          });
          // v3 在关闭时读取验证结果，v4 单独通知验证成功。
          const isV3 = "challenge" in props;
          captcha.onClose(() => finish(isV3));
          if (!isV3) captcha.onSuccess(() => finish(true));
        }

        if ("challenge" in props) {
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
            attach,
          );
        } else {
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
            attach,
          );
        }
      },
    );
    return result || false;
  } finally {
    finished = true;
    if (show.value) {
      show.value = false;
      // SDK 可能在同一轮回调中就绪并关闭，未实际渲染时跳过退场等待避免闪现。
      if (hasRendered) {
        await new Promise<void>((resolve) => {
          resolveLeave = resolve;
        });
      }
    }
  }
}

defineExpose({ displayBox });
</script>
<style lang="scss" scoped>
@use "./overlay-motion.scss" as motion;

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

@include motion.overlay("func-geetest", ".geetest-box");
</style>
