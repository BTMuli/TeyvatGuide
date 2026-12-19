<template>
  <span
    v-if="readonly"
    :aria-label="state.label"
    :title="state.label"
    class="user-follow-status"
    role="img"
  >
    <v-icon :size aria-hidden="true">{{ state.icon }}</v-icon>
  </span>
  <span v-else class="user-follow-control" @click.stop>
    <v-btn
      :aria-label="state.label"
      :class="{ following }"
      :disabled="disabled || loading"
      :icon="state.icon"
      :loading
      :size
      :style="{ fontSize: `${size / 2}px` }"
      :title="state.label"
      class="user-follow"
      type="button"
      variant="outlined"
      @click="emit('toggle')"
    >
      <template #loader>
        <v-progress-circular :size="size * 0.75" indeterminate tag="span" width="2" />
      </template>
    </v-btn>
  </span>
</template>

<script lang="ts" setup>
import { computed } from "vue";

type TUserFollowProps = {
  following: boolean;
  followed: boolean;
  size?: number;
  readonly?: boolean;
  loading?: boolean;
  disabled?: boolean;
};

const {
  following,
  followed,
  size = 16,
  readonly,
  loading,
  disabled,
} = defineProps<TUserFollowProps>();
const emit = defineEmits<{ toggle: [] }>();
const state = computed<{ icon: string; label: string }>(() => {
  if (following && followed) {
    return {
      icon: "mdi-account-multiple-check-outline",
      label: readonly ? "互相关注" : "互关，点击取关",
    };
  }
  if (following) {
    return { icon: "mdi-account-check-outline", label: readonly ? "已关注" : "已关注，点击取关" };
  }
  if (followed) {
    return { icon: "mdi-account-heart-outline", label: readonly ? "关注你" : "粉丝，点击回关" };
  }
  return { icon: "mdi-account-plus-outline", label: readonly ? "未关注" : "未关注，点击关注" };
});
</script>

<style lang="scss" scoped>
.user-follow-status,
.user-follow-control {
  display: inline-flex;
  flex-shrink: 0;
  align-items: center;
  color: var(--box-text-4);
}

.user-follow-control {
  cursor: default;
}

.user-follow {
  --follow-color: var(--tgc-od-white);

  display: inline-flex;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  border: 1px solid;
  border-radius: 4px;
  background: var(--box-bg-2);
  color: var(--follow-color);
  transition: color var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    --follow-color: var(--tgc-od-blue);
  }

  &.following {
    --follow-color: var(--tgc-od-green);

    &:hover {
      --follow-color: var(--tgc-od-red);
    }
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

html.default .user-follow {
  --follow-foreground: color-mix(in srgb, var(--follow-color) 62%, var(--app-page-content));

  color: var(--follow-foreground);
}

@media (prefers-reduced-motion: reduce) {
  .user-follow {
    transition: none;
  }
}
</style>
