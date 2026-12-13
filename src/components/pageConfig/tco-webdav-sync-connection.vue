<template>
  <div class="sync-connection">
    <div class="sync-fields sync-connection-fields">
      <label :for="serverAddressInputId">WebDAV 地址</label>
      <div class="sync-address-field">
        <v-text-field
          :id="serverAddressInputId"
          v-model="serverAddress"
          :disabled="busy"
          :error-messages="serverAddressError ? [serverAddressError] : []"
          autocomplete="off"
          density="compact"
          hide-details="auto"
          placeholder="https://example.com/dav/"
          variant="outlined"
        />
      </div>

      <label :for="usernameInputId">WebDAV 用户名</label>
      <v-text-field
        :id="usernameInputId"
        v-model="username"
        :disabled="busy"
        :error-messages="usernameError ? [usernameError] : []"
        autocomplete="username"
        density="compact"
        hide-details="auto"
        variant="outlined"
      />

      <label :for="passwordInputId">WebDAV 密码</label>
      <v-text-field
        :id="passwordInputId"
        v-model="password"
        :disabled="busy"
        :error-messages="passwordError ? [passwordError] : []"
        :placeholder="
          isSavedCredentialMatch || canRecoverSavedPassword ? '已记住密码，留空即可使用' : undefined
        "
        autocomplete="off"
        density="compact"
        hide-details="auto"
        type="password"
        variant="outlined"
      />
    </div>
    <div class="sync-connection-options">
      <div
        v-if="
          credentialStatus === undefined ||
          canOfferCredentialSave ||
          hasSavedCredential ||
          pendingCredentialSave ||
          credentialHint
        "
        class="sync-credential-actions"
      >
        <div class="sync-remember">
          <v-checkbox
            :disabled="credentialToggleDisabled"
            :model-value="credentialRemembered"
            density="compact"
            hide-details
            label="仅在本机安全记住密码"
            @update:model-value="setCredentialRemembered"
          />
        </div>
        <p v-if="credentialHint" class="sync-credential-hint">{{ credentialHint }}</p>
        <v-btn
          v-if="canForgetCredential"
          :disabled="busy"
          :loading="busyOperation === 'forget'"
          size="small"
          type="button"
          variant="text"
          @click="forgetCredential"
        >
          忘记已存密码
        </v-btn>
      </div>
      <div v-if="isHttp" class="sync-http">
        <v-checkbox
          v-model="unsafeHttp"
          :disabled="busy"
          density="compact"
          hide-details
          label="允许使用未加密的 HTTP"
        />
        <p>账号、密码和记录将明文传输，仅限可信网络。</p>
      </div>
      <div class="sync-compatibility">
        <v-checkbox
          v-model="compatibilityMode"
          :disabled="busy"
          density="compact"
          hide-details
          label="兼容模式"
        />
        <p v-if="compatibilityMode">使用独立目录，每次上传新增一份快照，按历史列表或 ID 拉取。</p>
      </div>
    </div>
  </div>
</template>

<script lang="ts" setup>
import { useWebdavSyncContext } from "@hooks/useWebdavSync.js";

const {
  serverAddressInputId,
  usernameInputId,
  passwordInputId,
  serverAddress,
  username,
  password,
  busy,
  serverAddressError,
  usernameError,
  passwordError,
  isSavedCredentialMatch,
  canRecoverSavedPassword,
  credentialStatus,
  canOfferCredentialSave,
  hasSavedCredential,
  pendingCredentialSave,
  credentialHint,
  credentialToggleDisabled,
  credentialRemembered,
  canForgetCredential,
  unsafeHttp,
  compatibilityMode,
  isHttp,
  busyOperation,
  setCredentialRemembered,
  forgetCredential,
} = useWebdavSyncContext();
</script>

<style lang="scss" scoped>
.sync-connection {
  display: flex;
  flex: 1;
  flex-direction: column;
  justify-content: space-between;
  gap: 16px;
  padding-block-start: 8px;
}

.sync-fields.sync-connection-fields {
  row-gap: 12px;
}

.sync-connection-options {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.sync-credential-actions {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 4px;

  > .v-btn {
    margin-inline-start: 32px;
  }
}

.sync-credential-hint {
  margin: 0;
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
  padding-inline-start: 32px;
}

.sync-remember {
  display: flex;
  min-width: 0;

  :deep(.v-selection-control) {
    min-height: 28px;
  }

  :deep(.v-label) {
    font-size: 14px;
  }
}

.sync-fields {
  display: grid;
  align-items: start;
  gap: 8px 12px;
  grid-template-columns: max-content minmax(0, 1fr);

  label {
    color: var(--box-text-2);
    font-size: 14px;
    line-height: 20px;
    padding-block-start: 10px;
  }
}

.sync-address-field {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 8px;
}

.sync-http,
.sync-compatibility {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0 12px;

  .v-checkbox {
    flex: 0 0 auto;
  }

  :deep(.v-selection-control) {
    min-height: 28px;
  }

  :deep(.v-label) {
    font-size: 14px;
  }

  p {
    margin: 0;
    color: var(--box-text-2);
    font-size: 12px;
    line-height: 16px;
  }
}

@media (width <= 480px) {
  .sync-fields {
    gap: 4px;
    grid-template-columns: minmax(0, 1fr);

    label {
      padding-block-start: 0;
    }
  }
}
</style>
