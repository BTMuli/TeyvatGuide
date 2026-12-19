<!-- 剧诗，角色&敌人 -->
<template>
  <div class="tuc-ae-box">
    <div class="tuc-avatars">
      <div class="tuc-ae-title">上场角色</div>
      <div class="tuc-ae-grid">
        <TItembox
          v-for="avatar in props.avatars"
          :key="avatar.avatar_id"
          :model-value="getAvatarBox(avatar)"
        />
      </div>
    </div>
    <div class="tuc-enemies">
      <div class="tuc-ae-title">讨伐列表</div>
      <div class="tuc-ae-flex">
        <div v-for="(enemy, idx) in props.enemies" :key="idx" class="tuc-enemy">
          <div class="tuc-enemy-icon">
            <TMiImg :size="40" :ori="true" :src="enemy.icon" alt="icon" />
          </div>
          <div class="tuc-enemy-info">
            <span>{{ enemy.name }}</span>
            <span>Lv.{{ enemy.level }}</span>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
<script lang="ts" setup>
import TItembox, { type TItemBoxData } from "@comp/app/t-item-box.vue";
import TMiImg from "@comp/app/t-mi-img.vue";
import gameEnum from "@enum/game.js";
import { getRcStar, getZhElement } from "@utils/common/toolFunc.js";
import { getWikiBrief } from "@utils/game/wikiBrief.js";

type TucAeBoxProps = {
  /* 上场角色数据 */
  avatars: Array<TGApp.Game.Combat.Avatar>;
  /* 敌人数据 */
  enemies: Array<TGApp.Game.Combat.Enemy>;
};

const props = defineProps<TucAeBoxProps>();

function getAvatarBox(item: TGApp.Game.Combat.Avatar): TItemBoxData {
  const findAvatar = getWikiBrief(item.avatar_id);
  let findWeapon;
  if (findAvatar) {
    findWeapon = findAvatar.weapon;
  }
  const avatarType = gameEnum.combat.avatarTypeDesc(item.avatar_type).replace("角色", "");
  return {
    bg: `/icon/bg/${getRcStar(item.avatar_id, item.rarity)}-BGC.webp`,
    clickable: false,
    display: "inner",
    height: "80px",
    icon: `/WIKI/character/${item.avatar_id}.webp`,
    innerHeight: 20,
    innerText: findAvatar ? findAvatar.name : item.name,
    lt:
      item.element === "None"
        ? findWeapon
          ? `/icon/weapon/${findWeapon}.webp`
          : ""
        : `/icon/element/${getZhElement(item.element)}元素.webp`,
    ltSize: "20px",
    innerBlur: "4px",
    rt: avatarType,
    rtSize: avatarType === "" ? "" : "20px",
    size: "80px",
  };
}
</script>
<style lang="scss" scoped>
.tuc-ae-box {
  position: relative;
  display: flex;
  width: 100%;
  box-sizing: border-box;
  align-items: stretch;
  justify-content: space-between;
  padding: 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-2);
  gap: 16px;
}

.tuc-avatars {
  position: relative;
  display: flex;
  width: 100%;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  row-gap: 4px;
}

.tuc-ae-title {
  color: var(--box-text-2);
  font-family: var(--font-title);
  font-weight: normal;
  white-space: nowrap;
}

.tuc-ae-grid {
  position: relative;
  display: grid;
  margin: 0 auto;
  gap: 8px;
  grid-template-columns: repeat(4, 80px);

  :deep(.tib-box) {
    filter: drop-shadow(0 2px 3px var(--common-shadow-1));
  }

  :deep(.tib-rt) {
    width: auto;
    min-width: 32px;
    padding: 0 4px;
    background: var(--tgc-od-red);
    font-size: 12px;
  }
}

.tuc-enemies {
  position: relative;
  display: flex;
  width: 100%;
  flex-direction: column;
  align-items: center;
  justify-content: flex-start;
  padding-left: 16px;
  border-left: 1px solid var(--common-shadow-1);
  row-gap: 4px;
}

.tuc-ae-flex {
  position: relative;
  display: flex;
  width: 100%;
  height: 100%;
  flex-wrap: wrap-reverse;
  align-items: center;
  justify-content: center;
  gap: 4px 8px;
}

.tuc-enemy {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 4px 16px 4px 4px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 40px;
  background: var(--box-bg-3);
  box-shadow: 0 2px 4px var(--common-shadow-1);
  column-gap: 4px;
  white-space: nowrap;
}

.tuc-enemy-icon {
  position: relative;
  overflow: hidden;
  width: 40px;
  height: 40px;
  flex-shrink: 0;
  border-radius: 50%;
  background: var(--box-bg-4);

  img {
    width: 100%;
    height: 100%;
  }
}

.tuc-enemy-info {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
  font-size: 12px;

  span {
    line-height: 16px;

    &:first-child {
      font-family: var(--font-title);
      font-weight: normal;
    }
  }
}
</style>
