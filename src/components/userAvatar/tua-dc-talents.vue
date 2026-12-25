<template>
  <div class="tua-dct-box">
    <TuaDcTalentItem
      v-for="skill in props.modelValue"
      :key="skill.skill_id"
      v-model:selected="selected"
      :highlighted="props.highlighted === `S${skill.skill_id}`"
      :skill
      @character-link="emits('characterLink', $event)"
    />
  </div>
</template>
<script lang="ts" setup>
import TuaDcTalentItem from "@comp/userAvatar/tua-dc-talent-item.vue";

type TuaDcTalentsProps = {
  modelValue: Array<TGApp.Game.Avatar.Skill>;
  highlighted: string;
};

const props = defineProps<TuaDcTalentsProps>();
const emits = defineEmits<{ characterLink: [event: CustomEvent<string>] }>();
const selected = defineModel<string>("selected", { required: true });
</script>
<style lang="css" scoped>
.tua-dct-box {
  position: relative;
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
}
</style>
