<template>
  <TopOverlay
    v-model="visible"
    :closeDisabled="busy"
    :contentMaxHeight="conflictsExpanded ? 'min(640px, calc(100vh - 160px))' : undefined"
    :outerClose="false"
    :showShare="false"
    :titleId
    closeAriaLabel="关闭跨设备同步"
    panelWidth="560px"
  >
    <template #icon>
      <v-icon icon="mdi-cloud-sync-outline" />
    </template>

    <template #header>
      <div class="sync-header">
        <div class="sync-heading">
          <h2 :id="titleId">跨设备同步</h2>
          <p>上传祈愿与高难记录，不含登录信息；拉取只补缺失，不覆盖、不删除。</p>
        </div>
        <v-stepper v-model="step" alt-labels class="sync-stepper" flat>
          <v-stepper-header>
            <template v-for="item in stepItems" :key="item.id">
              <v-stepper-item
                :complete="step > item.id"
                :disabled="busy || item.id > step"
                :title="item.title"
                :value="item.id"
              />
              <v-divider v-if="item.id < stepItems.length" />
            </template>
          </v-stepper-header>
        </v-stepper>
      </div>
    </template>

    <div class="sync-content">
      <template v-if="step === 1">
        <div class="sync-fields">
          <label :for="serverAddressInputId">WebDAV 地址</label>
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
            :hint="credentialHint"
            autocomplete="off"
            density="compact"
            hide-details="auto"
            persistent-hint
            type="password"
            variant="outlined"
          />
        </div>

        <div v-if="isHttp" class="sync-http">
          <v-checkbox
            v-model="unsafeHttp"
            :disabled="busy"
            density="compact"
            hide-details
            label="允许使用未加密的 HTTP"
          />
          <p class="sync-warning">HTTP 会明文传输账号、密码和记录，仅应在可信网络中使用。</p>
        </div>
      </template>

      <template v-else>
        <div class="sync-fields">
          <label :for="directoryInputId">WebDAV 目录</label>
          <v-text-field
            :id="directoryInputId"
            v-model="directory"
            :disabled="busy"
            :error-messages="directoryError ? [directoryError] : []"
            autocomplete="off"
            density="compact"
            hide-details="auto"
            placeholder="留空使用地址本身，如 TeyvatGuide"
            variant="outlined"
          />

          <label :for="historyInputId">{{ HistoryIdLabel }}</label>
          <v-text-field
            :id="historyInputId"
            v-model="historyId"
            :disabled="busy"
            autocomplete="off"
            density="compact"
            hide-details
            placeholder="留空使用最新快照（仅拉取）"
            variant="outlined"
          />

          <div class="sync-directory-actions">
            <v-btn
              :disabled="!canUseConnection"
              :loading="busyOperation === 'test'"
              prepend-icon="mdi-lan-connect"
              size="small"
              type="button"
              variant="outlined"
              @click="testConnection"
            >
              测试连接
            </v-btn>
            <div
              v-if="credentialStatus === undefined || canOfferCredentialSave || hasSavedCredential"
              class="sync-remember"
            >
              <v-checkbox
                :disabled="credentialToggleDisabled"
                :model-value="hasSavedCredential"
                density="compact"
                hide-details
                label="仅在本机安全记住密码"
                @update:model-value="setCredentialRemembered"
              />
            </div>
          </div>
        </div>
      </template>

      <div v-if="step === 2 && (publishText || pullStatusText)" role="status">
        <p v-if="publishText" class="sync-result">{{ publishText }}</p>
        <p v-if="publishedId" class="sync-result">
          快照 ID：
          <code>{{ publishedId }}</code>
        </p>
        <v-btn
          v-if="confirmationPending"
          :disabled="busy || waitingForSavedPassword"
          :loading="busyOperation === 'check'"
          size="small"
          type="button"
          variant="text"
          @click="checkPublish"
        >
          核对是否为最新
        </v-btn>
        <p v-if="pullStatusText" class="sync-result">{{ pullStatusText }}</p>
      </div>
      <fieldset v-if="step === 2 && adoptionOptions.length > 0" class="sync-adoption">
        <legend>可选：采用快照中的高难记录</legend>
        <p class="sync-warning">
          将替换所选类型的全部冲突（含未展示的冲突），可能换回较旧成绩；祈愿与未选类型保持不变。
        </p>
        <div class="sync-adoption-options">
          <v-checkbox
            v-for="option in adoptionOptions"
            :key="option.table"
            v-model="selectedAdoptionTypes"
            :disabled="busy"
            :label="`${conflictTableLabel(option.table)}（${option.conflicts} 条冲突）`"
            :value="option.table"
            density="compact"
            hide-details
          />
        </div>
        <v-btn
          :disabled="busy || waitingForSavedPassword || selectedAdoptionTypes.length === 0"
          :loading="busyOperation === 'adopt'"
          size="small"
          type="button"
          variant="outlined"
          @click="adoptConflicts"
        >
          采用所选类型的快照记录
        </v-btn>
      </fieldset>
      <div
        v-if="step === 2 && (conflictDetails.length > 0 || omittedConflicts > 0)"
        class="sync-conflicts"
      >
        <button
          :aria-controls="conflictDetailsId"
          :aria-expanded="conflictsExpanded"
          :disabled="busy"
          class="sync-conflict-toggle"
          type="button"
          @click="conflictsExpanded = !conflictsExpanded"
        >
          {{ conflictsExpanded ? "收起冲突详情" : "查看冲突详情" }}
        </button>
        <div v-show="conflictsExpanded" :id="conflictDetailsId">
          <template v-if="conflictsExpanded">
            <ul v-if="conflictDetails.length > 0" class="sync-conflict-list" role="list">
              <li
                v-for="conflict in conflictDetails"
                :key="`${conflict.table}:${conflict.uid}:${conflict.id}`"
                class="sync-conflict-record"
              >
                <h3>{{ conflictTableLabel(conflict.table) }}</h3>
                <p class="sync-conflict-meta">
                  <span>{{ conflictFieldLabel(conflict.table, "id") }}：{{ conflict.id }}</span>
                  <span>快照 UID：{{ maskUidTail(conflict.uid) }}</span>
                  <span>{{ formatConflictTime(conflict) }}</span>
                </p>
                <table class="sync-conflict-fields">
                  <thead>
                    <tr>
                      <th scope="col">不同的字段</th>
                      <th scope="col">本机（已保留）</th>
                      <th scope="col">快照</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr v-for="change in conflict.changes" :key="change.field">
                      <th scope="row">{{ conflictFieldLabel(conflict.table, change.field) }}</th>
                      <template v-if="change.values !== undefined">
                        <td>{{ formatConflictValue(change.field, change.values.local) }}</td>
                        <td>{{ formatConflictValue(change.field, change.values.snapshot) }}</td>
                      </template>
                      <td v-else class="sync-conflict-hidden-value" colspan="2">不展示具体内容</td>
                    </tr>
                  </tbody>
                </table>
              </li>
            </ul>
            <p v-if="omittedConflicts > 0" class="sync-conflict-omitted">
              另有 {{ omittedConflicts }} 条冲突未展示详情。
            </p>
          </template>
        </div>
      </div>
    </div>

    <template #footerStart>{{ footerHint }}</template>

    <template #footer>
      <v-btn
        v-if="step === 2"
        :disabled="busy"
        type="button"
        variant="text"
        @click="goBackToConnectionStep"
      >
        上一步
      </v-btn>
      <v-btn
        v-if="step === 1"
        :disabled="!canContinue"
        type="button"
        variant="flat"
        @click="goToDirectoryStep"
      >
        下一步
      </v-btn>
      <template v-else>
        <v-btn
          :disabled="!canUseConnection"
          :loading="busyOperation === 'pull'"
          prepend-icon="mdi-cloud-download-outline"
          type="button"
          variant="outlined"
          @click="sync('pull')"
        >
          拉取记录
        </v-btn>
        <v-btn
          :disabled="!canUseConnection"
          :loading="busyOperation === 'publish'"
          prepend-icon="mdi-cloud-upload-outline"
          type="button"
          variant="flat"
          @click="sync('publish')"
        >
          上传记录
        </v-btn>
      </template>
    </template>
  </TopOverlay>
</template>

<script lang="ts" setup>
import TopOverlay from "@comp/app/top-overlay.vue";
import showDialog from "@comp/func/dialog.js";
import showSnackbar from "@comp/func/snackbar.js";
import TGSqlite from "@Sql/index.js";
import useAppStore from "@store/app.js";
import { invoke } from "@tauri-apps/api/core";
import { maskUidTail } from "@utils/display/TGUid.js";
import { computed, ref, shallowRef, useId, watch } from "vue";

const ConflictTableLabel = {
  GachaRecords: "祈愿记录",
  SpiralAbyss: "深境螺旋",
  RoleCombat: "幻想真境剧诗",
  HardChallenge: "幽境危战",
};

const ConflictFieldLabel = {
  id: "期次",
  uid: "游戏 UID",
  gachaType: "祈愿卡池",
  uigfType: "归并卡池",
  time: "祈愿时间",
  itemId: "物品 ID",
  name: "期次名称",
  type: "物品类型",
  rank: "稀有度",
  count: "数量",
  startTime: "开始时间",
  endTime: "结束时间",
  totalBattleTimes: "总战斗次数",
  totalWinTimes: "总胜利次数",
  maxFloor: "最深抵达",
  totalStar: "总星数",
  isUnlock: "是否解锁",
  revealRank: "出战次数排行",
  defeatRank: "最多击败排行",
  damageRank: "最强一击排行",
  takeDamageRank: "最多承伤排行",
  normalSkillRank: "元素战技排行",
  energySkillRank: "元素爆发排行",
  floors: "楼层详情",
  skippedFloor: "跳过楼层",
  hasData: "有战绩",
  hasDetailData: "有战绩详情",
  stat: "战绩概况",
  detail: "战斗详情",
  single: "单人战绩",
  mp: "联机战绩",
  blings: "赋光角色",
};

type SyncConflictTable = keyof typeof ConflictTableLabel;
type SyncConflictField = keyof typeof ConflictFieldLabel;
type SyncConflictValue = string | number | boolean | null;

/**
 * 冲突记录的快照身份与本机/快照差异；不含原始详情。
 * @since Beta v0.14.2
 */
type SyncConflictDetail = {
  table: SyncConflictTable;
  uid: string;
  id: string;
  time: string;
  endTime: string | null;
  changes: Array<{
    field: SyncConflictField;
    values?: { local: SyncConflictValue; snapshot: SyncConflictValue };
  }>;
};

/**
 * 实际导入、采用与保留的记录数。
 * @since Beta v0.14.2
 */
type SyncCount = {
  inserted: number;
  identical: number;
  conflicts: number;
  adopted: number;
};

/**
 * 可手动采用的高难类型，不包含祈愿。
 * @since Beta v0.14.2
 */
type SyncChallengeTable = Exclude<SyncConflictTable, "GachaRecords">;

/**
 * 各类型全部本机冲突的基线摘要；采用时只发送所选类型。
 * @since Beta v0.14.2
 */
type SyncConflictBaselines = Partial<Record<SyncChallengeTable, string>>;

/**
 * 按全部冲突计数的可选采用项，不依赖有界明细。
 * @since Beta v0.14.2
 */
type SyncAdoptionOption = {
  table: SyncChallengeTable;
  conflicts: number;
  baseline: string;
};

/**
 * 拉取结果、固定快照来源和完整冲突基线；明细仅用于有界展示。
 * @since Beta v0.14.2
 */
type SyncImportStats = {
  gachaRecords: SyncCount;
  spiralAbyss: SyncCount;
  roleCombat: SyncCount;
  hardChallenge: SyncCount;
  conflictDetails: Array<SyncConflictDetail>;
  omittedConflicts: number;
  conflictBaselines: SyncConflictBaselines;
  source: { snapshotId: string; sha256: string };
};

/**
 * 手动同步的操作方向。
 * @since Beta v0.14.2
 */
type SyncOperation = "publish" | "pull";

/**
 * 同步向导的步骤编号。
 * @since Beta v0.14.2
 */
type SyncStep = 1 | 2;

/**
 * WebDAV 地址与目录合成后的目标。
 * @since Beta v0.14.2
 */
type ComposedEndpoint = {
  address: string;
  protocol: "http:" | "https:";
};

type SyncEndpoint = { address: string; username: string };
type SyncSettings = SyncEndpoint & { protocol: "http:" | "https:" };
type SyncConnection = SyncEndpoint & {
  password: string | null;
  useProxy: boolean;
  unsafeHttp: boolean;
};

/**
 * 后端仅在历史对象读回验证后返回 ID；确认最新快照是独立结果。
 * @since Beta v0.14.2
 */
type PublishOutcome = {
  snapshotId: string;
  historicalVerified: true;
  currentConfirmed: boolean;
  currentIssue: "conflict" | "auth" | "unknown" | null;
};

/**
 * 只包含系统凭据状态和凭据绑定信息，不包含密码。
 * @since Beta v0.14.2
 */
type SyncCredentialStatus = {
  available: boolean;
  maxPasswordBytes: number;
  hasSaved: boolean;
  saved: SyncEndpoint | null;
};

const AddressKey = "teyvatGuideSyncAddress";
const DirectoryKey = "teyvatGuideSyncDirectory";
const UsernameKey = "teyvatGuideSyncUsername";
const HistoryIdLabel = "历史快照 ID";
const stepItems: Array<{ id: SyncStep; title: string }> = [
  { id: 1, title: "连接" },
  { id: 2, title: "目录" },
];
const visible = defineModel<boolean>({ default: false });
const titleId = useId();
const conflictDetailsId = useId();
const serverAddressInputId = useId();
const directoryInputId = useId();
const usernameInputId = useId();
const passwordInputId = useId();
const historyInputId = useId();
const appStore = useAppStore();
const serverAddress = ref<string>(localStorage.getItem(AddressKey) ?? "");
const directory = ref<string>(localStorage.getItem(DirectoryKey) ?? "");
const username = ref<string>(localStorage.getItem(UsernameKey) ?? "");
const password = ref<string>("");
const historyId = ref<string>("");
const unsafeHttp = ref<boolean>(false);
const step = ref<SyncStep>(1);
const busyOperation = ref<SyncOperation | "save" | "forget" | "check" | "adopt" | "test" | null>(
  null,
);
const busy = computed<boolean>(() => busyOperation.value !== null);
const credentialStatus = shallowRef<SyncCredentialStatus | null | undefined>(undefined);
const publishText = ref<string>("");
const publishedId = ref<string>("");
const confirmationPending = ref<boolean>(false);
const pullError = ref<string>("");
const pullStats = shallowRef<SyncImportStats | null>(null);
const selectedAdoptionTypes = ref<Array<SyncChallengeTable>>([]);
const conflictsExpanded = ref<boolean>(false);
const adoptionOptions = computed<Array<SyncAdoptionOption>>(() => {
  const stats = pullStats.value;
  if (stats === null) return [];
  const options: Array<{ table: SyncChallengeTable; conflicts: number }> = [
    { table: "SpiralAbyss", conflicts: stats.spiralAbyss.conflicts },
    { table: "RoleCombat", conflicts: stats.roleCombat.conflicts },
    { table: "HardChallenge", conflicts: stats.hardChallenge.conflicts },
  ];
  return options.flatMap((option) => {
    const baseline = stats.conflictBaselines[option.table];
    return option.conflicts > 0 && baseline !== undefined ? [{ ...option, baseline }] : [];
  });
});
const conflictDetails = computed<Array<SyncConflictDetail>>(
  () => pullStats.value?.conflictDetails ?? [],
);
const omittedConflicts = computed<number>(() => pullStats.value?.omittedConflicts ?? 0);
const pullStatusText = computed<string>(() => {
  const stats = pullStats.value;
  return stats === null ? pullError.value : summarize(stats);
});
const syncSettings = computed<SyncSettings | null>(getSettings);
const isHttp = computed<boolean>(() =>
  serverAddress.value.trim().toLowerCase().startsWith("http://"),
);
const serverAddressError = computed<string>(() => {
  const value = serverAddress.value.trim();
  if (value === "") return "";
  return parseBaseAddress(value) === null ? "请输入不含账号、查询或片段的 HTTP(S) 地址。" : "";
});
const usernameError = computed<string>(() => {
  const value = username.value.trim();
  if (value === "") return "";
  return isValidUsername(value) ? "" : "用户名不能包含冒号或控制字符。";
});
const directoryError = computed<string>(() => {
  const value = directory.value.trim();
  if (value === "") return "";
  return parseDirectory(value) === null ? "目录不能包含 ..、空段、查询或片段。" : "";
});
const canUseEndpoint = computed<boolean>(
  () =>
    syncSettings.value !== null && (syncSettings.value.protocol === "https:" || unsafeHttp.value),
);
const canOfferCredentialSave = computed<boolean>(() => credentialStatus.value?.available === true);
const passwordBytes = computed<number>(() => new TextEncoder().encode(password.value).length);
const passwordError = computed<string>(() => {
  if (password.value === "") return "";
  return passwordBytes.value <= 4096 && !hasControlChars(password.value)
    ? ""
    : "密码不能包含控制字符，且不超过 4096 个 UTF-8 字节。";
});
const canSaveCredential = computed<boolean>(() => {
  const status = credentialStatus.value;
  return (
    status?.available === true &&
    canUseEndpoint.value &&
    passwordBytes.value > 0 &&
    passwordBytes.value <= status.maxPasswordBytes
  );
});
const hasSavedCredential = computed<boolean>(() => credentialStatus.value?.hasSaved === true);
const credentialToggleDisabled = computed<boolean>(() => {
  if (busy.value || credentialStatus.value === undefined) return true;
  return !canSaveCredential.value && !hasSavedCredential.value;
});
const waitingForSavedPassword = computed<boolean>(
  () => !password.value && credentialStatus.value === undefined,
);
const canUseSavedPassword = computed<boolean>(() => {
  const status = credentialStatus.value;
  const settings = syncSettings.value;
  return (
    status?.available === true &&
    status.hasSaved &&
    canUseEndpoint.value &&
    status.saved !== null &&
    status.saved.address === settings?.address &&
    status.saved.username === settings.username
  );
});
const credentialHint = computed<string>(() => {
  const status = credentialStatus.value;
  if (status === undefined) return "正在查询本机密码状态…";
  if (status === null) return "系统凭据库不可用，可手动输入密码。";
  if (
    status.available &&
    status.maxPasswordBytes > 0 &&
    passwordBytes.value > status.maxPasswordBytes
  ) {
    return `当前系统凭据库最多支持 ${status.maxPasswordBytes} 个 UTF-8 字节，可继续手动同步。`;
  }
  if (!status.available) return "系统凭据库不可用，可手动输入密码。";
  if (isHttp.value && !unsafeHttp.value) return "允许 HTTP 后才能保存或使用本机密码。";
  if (canUseSavedPassword.value) return "留空将尝试使用本机已保存的密码。";
  if (status.hasSaved) {
    return status.saved === null
      ? "没有可用的本机密码，请手动输入或重新保存。"
      : "本机已记住其他地址、目录或账号的密码，请手动输入。";
  }
  return "";
});
const canContinue = computed<boolean>(() => {
  if (busy.value || waitingForSavedPassword.value) return false;
  if (parseBaseAddress(serverAddress.value) === null) return false;
  if (isHttp.value && !unsafeHttp.value) return false;
  if (!isValidUsername(username.value.trim())) return false;
  if (passwordError.value !== "") return false;
  return passwordBytes.value > 0 || hasSavedCredential.value;
});
const canUseConnection = computed<boolean>(() => {
  if (busy.value || waitingForSavedPassword.value) return false;
  if (!canUseEndpoint.value || directoryError.value !== "" || passwordError.value !== "") {
    return false;
  }
  return passwordBytes.value > 0 || canUseSavedPassword.value;
});
const footerHint = computed<string>(() => {
  if (waitingForSavedPassword.value) return "正在查询本机密码状态…";
  if (step.value === 1) {
    if (parseBaseAddress(serverAddress.value) === null) {
      return "请填写有效的 WebDAV 地址和用户名。";
    }
    if (!isValidUsername(username.value.trim())) {
      return "请填写有效的 WebDAV 用户名。";
    }
    if (isHttp.value && !unsafeHttp.value) {
      return "使用 HTTP 前请勾选「允许使用未加密的 HTTP」。";
    }
    if (passwordError.value !== "") return "请检查密码格式。";
    if (passwordBytes.value === 0 && !hasSavedCredential.value) {
      return "请输入密码，或使用本机已保存的密码。";
    }
    return "下一步填写目录，并可测试连接。";
  }
  if (!canUseEndpoint.value) return "请检查 WebDAV 地址、目录和 HTTP 安全选项。";
  if (passwordError.value !== "") return "请返回上一步检查密码格式。";
  if (passwordBytes.value === 0 && !canUseSavedPassword.value) {
    return "目录或账号已变化，请返回上一步输入密码。";
  }
  return "测试连接只读取目录，不会写入远程内容。";
});

let panelVersion = 0;
let endpointVersion = 0;
let historyVersion = 0;
let latestStatusRequest = 0;

watch(
  pullStats,
  () => {
    selectedAdoptionTypes.value = [];
  },
  { flush: "sync" },
);

watch(
  visible,
  (isVisible, _, onCleanup) => {
    onCleanup(() => {
      panelVersion += 1;
    });
    if (isVisible) {
      step.value = 1;
      void refreshCredentialStatus();
      return;
    }
    credentialStatus.value = undefined;
    password.value = "";
    unsafeHttp.value = false;
    resetResult();
  },
  { immediate: true, flush: "sync" },
);

watch(
  [serverAddress, username],
  ([currentAddress], [previousAddress]) => {
    endpointVersion += 1;
    resetResult();
    // 地址或账号改变后，手输密码不能用于新的连接。
    password.value = "";
    if (currentAddress !== previousAddress) unsafeHttp.value = false;
  },
  { flush: "sync" },
);

watch(
  directory,
  () => {
    endpointVersion += 1;
    resetResult();
    // 目录在第二步填写，保留刚输入的手输密码以完成本次向导。
  },
  { flush: "sync" },
);

watch(
  historyId,
  () => {
    historyVersion += 1;
    resetResult("pull");
  },
  { flush: "sync" },
);

/**
 * 校验 WebDAV 地址，拒绝账号、查询、片段和非 HTTP(S) 协议。
 * @since Beta v0.14.2
 * @param value - 原始输入
 * @returns 解析后的地址；无效时返回 null
 */
function parseBaseAddress(value: string): URL | null {
  const text = value.trim();
  if (text === "" || text.length > 4096 || text.includes("?") || text.includes("#")) return null;
  try {
    const url = new URL(text);
    if (
      (url.protocol !== "http:" && url.protocol !== "https:") ||
      url.hostname === "" ||
      url.username !== "" ||
      url.password !== "" ||
      url.search !== "" ||
      url.hash !== ""
    ) {
      return null;
    }
    return url;
  } catch {
    return null;
  }
}

/**
 * 拆分目录为单一路径段，拒绝越级、空段和 URL 结构字符。
 * @since Beta v0.14.2
 * @param value - 原始目录
 * @returns 路径段；空目录返回空数组，无效时返回 null
 */
function parseDirectory(value: string): Array<string> | null {
  const text = value.trim();
  if (text === "") return [];
  if (
    text.length > 2048 ||
    text.includes("\\") ||
    text.includes("?") ||
    text.includes("#") ||
    hasControlChars(text)
  ) {
    return null;
  }
  const trimmed = text.replace(/^\/+|\/+$/g, "");
  if (trimmed === "") return [];
  const segments = trimmed.split("/");
  return segments.some((segment) => segment === "" || segment === "." || segment === "..")
    ? null
    : segments;
}

/**
 * 判断文本是否包含控制字符。
 * @since Beta v0.14.2
 * @param value - 待检查文本
 * @returns 是否包含控制字符
 */
function hasControlChars(value: string): boolean {
  for (const character of value) {
    const code = character.codePointAt(0);
    if (code !== undefined && (code < 0x20 || code === 0x7f)) return true;
  }
  return false;
}

/**
 * 判断 WebDAV 用户名是否符合后端约束。
 * @since Beta v0.14.2
 * @param value - 去除首尾空白后的用户名
 * @returns 是否有效
 */
function isValidUsername(value: string): boolean {
  return (
    value.length > 0 && value.length <= 1024 && !value.includes(":") && !hasControlChars(value)
  );
}

/**
 * 把 WebDAV 地址与目录合成为后端使用的完整目录 URL。
 * @since Beta v0.14.2
 * @returns 合法目标；地址或目录无效时返回 null
 */
function composeEndpoint(): ComposedEndpoint | null {
  const baseText = serverAddress.value.trim();
  const base = parseBaseAddress(baseText);
  if (base === null) return null;
  const segments = parseDirectory(directory.value);
  if (segments === null) return null;
  const protocol: ComposedEndpoint["protocol"] = base.protocol === "http:" ? "http:" : "https:";
  // 目录为空时保留地址原文，兼容旧版本按完整目录地址保存的本机凭据。
  if (segments.length === 0) return { address: baseText, protocol };
  const basePath = base.pathname.replace(/^\/+|\/+$/g, "");
  const encoded = segments.map((segment) => encodeURIComponent(segment));
  base.pathname = `/${[basePath, ...encoded].filter((part) => part !== "").join("/")}/`;
  const address = base.toString();
  return address.length <= 4096 ? { address, protocol } : null;
}

function getSettings(): SyncSettings | null {
  const endpoint = composeEndpoint();
  const account = username.value.trim();
  if (endpoint === null || !isValidUsername(account)) return null;
  return { address: endpoint.address, username: account, protocol: endpoint.protocol };
}

function persistEndpoint(): void {
  localStorage.setItem(AddressKey, serverAddress.value.trim());
  localStorage.setItem(DirectoryKey, directory.value.trim());
  localStorage.setItem(UsernameKey, username.value.trim());
}

function isCurrentPanel(version: number): boolean {
  return visible.value && version === panelVersion;
}

function isCurrentEndpoint(panelAtStart: number, endpointAtStart: number): boolean {
  return isCurrentPanel(panelAtStart) && endpointVersion === endpointAtStart;
}

async function refreshCredentialStatus(): Promise<void> {
  if (!visible.value) return;
  const version = panelVersion;
  const request = ++latestStatusRequest;
  credentialStatus.value = undefined;
  let status: SyncCredentialStatus | null = null;
  try {
    status = await invoke<SyncCredentialStatus>("plugin:record-sync|credential_status");
  } catch {
    // 手动输入不依赖凭据状态。
  }
  if (isCurrentPanel(version) && request === latestStatusRequest) credentialStatus.value = status;
}

function setCredentialRemembered(next: boolean | null): void {
  if (next === true) void saveCredential();
  else if (next === false) void forgetCredential();
}

async function saveCredential(): Promise<void> {
  const settings = syncSettings.value;
  if (!visible.value || busy.value || !settings || !canSaveCredential.value) return;
  const panelAtStart = panelVersion;
  const endpointAtStart = endpointVersion;
  busyOperation.value = "save";
  let saved = false;
  try {
    await invoke<void>("plugin:record-sync|save_credential", {
      address: settings.address,
      username: settings.username,
      password: password.value,
      unsafeHttp: unsafeHttp.value,
    });
    saved = true;
    if (isCurrentEndpoint(panelAtStart, endpointAtStart)) password.value = "";
    if (endpointVersion === endpointAtStart) persistEndpoint();
    if (isCurrentEndpoint(panelAtStart, endpointAtStart)) {
      showSnackbar.success("已在本机安全记住密码。");
    }
  } catch (error) {
    if (isCurrentEndpoint(panelAtStart, endpointAtStart)) {
      if (saved) {
        showSnackbar.warn("密码已保存，但未能记住 WebDAV 地址、目录和用户名。");
      } else {
        showSnackbar.error(describeFailure(error, "未能在本机保存密码，可继续手动输入。"));
      }
    }
  } finally {
    void refreshCredentialStatus();
    busyOperation.value = null;
  }
}

async function forgetCredential(): Promise<void> {
  if (!visible.value || busy.value || !hasSavedCredential.value) return;
  const version = panelVersion;
  busyOperation.value = "forget";
  try {
    await invoke<void>("plugin:record-sync|forget_credential");
    if (isCurrentPanel(version)) showSnackbar.success("已忘记本机保存的密码。");
  } catch (error) {
    if (isCurrentPanel(version)) {
      showSnackbar.error(describeFailure(error, "未能忘记本机密码，请重试。"));
    }
  } finally {
    void refreshCredentialStatus();
    busyOperation.value = null;
  }
}

function describeFailure(
  error: unknown,
  fallback = "同步失败，请检查 WebDAV 配置、网络和数据后重试。",
): string {
  if (typeof error === "string" && (error.startsWith("WEBDAV_") || error.startsWith("SYNC_"))) {
    return error;
  }
  return fallback;
}

function conflictTableLabel(table: SyncConflictTable): string {
  return ConflictTableLabel[table];
}

function conflictFieldLabel(table: SyncConflictTable, field: SyncConflictField): string {
  if (table === "GachaRecords") {
    if (field === "id") return "祈愿 ID";
    if (field === "name") return "祈愿名称";
  }
  return ConflictFieldLabel[field];
}

function formatConflictTime(conflict: SyncConflictDetail): string {
  if (conflict.table === "GachaRecords") return `快照祈愿时间：${conflict.time}`;
  const time =
    conflict.endTime === null ? conflict.time : `${conflict.time} 至 ${conflict.endTime}`;
  return `快照时间：${time}`;
}

function formatConflictValue(field: SyncConflictField, value: SyncConflictValue): string {
  if (value === null) return "无值";
  if (value === "") return "空文本";
  if (typeof value === "boolean") return value ? "是" : "否";
  return field === "uid" ? maskUidTail(value) : String(value);
}

function resetResult(operation?: SyncOperation): void {
  if (operation !== "pull") {
    publishText.value = "";
    publishedId.value = "";
    confirmationPending.value = false;
  }
  if (operation !== "publish") {
    conflictsExpanded.value = false;
    pullStats.value = null;
    pullError.value = "";
  }
}

function summarize(stats: SyncImportStats): string {
  const rows = [
    { label: "祈愿", ...stats.gachaRecords },
    { label: "深渊", ...stats.spiralAbyss },
    { label: "剧诗", ...stats.roleCombat },
    { label: "危战", ...stats.hardChallenge },
  ];
  const inserted = rows.reduce((sum, row) => sum + row.inserted, 0);
  const adopted = rows.reduce((sum, row) => sum + row.adopted, 0);
  const identical = rows.reduce((sum, row) => sum + row.identical, 0);
  const skipped = rows.filter((row) => row.conflicts > 0);
  const adoption = adopted > 0 ? `，已采用快照记录 ${adopted} 条` : "";
  const summary = `新增 ${inserted} 条${adoption}，已有相同记录 ${identical} 条。`;
  if (skipped.length === 0) return summary;
  const conflicts = skipped.map((row) => `${row.label} ${row.conflicts} 条`).join("、");
  return `${summary} 以下冲突已保留本机版本：${conflicts}。`;
}

/**
 * 手动输入优先；仅完整目录地址和用户名匹配时使用已保存的密码。
 * @since Beta v0.14.2
 * @returns 本次操作的连接参数，未满足条件时提示并返回空值
 */
function getSyncConnection(): SyncConnection | null {
  const settings = syncSettings.value;
  if (!settings || !canUseEndpoint.value) {
    showSnackbar.error("请检查 WebDAV 地址、目录、用户名和 HTTP 安全选项。");
    return null;
  }
  const manualPassword = password.value;
  if (!manualPassword && !canUseSavedPassword.value) {
    showSnackbar.error("请输入 WebDAV 密码。");
    return null;
  }
  return {
    address: settings.address,
    username: settings.username,
    password: manualPassword || null,
    useProxy: appStore.useProxy,
    unsafeHttp: unsafeHttp.value,
  };
}

/**
 * 只读测试当前地址、目录和账号密码。
 * @since Beta v0.14.2
 */
async function testConnection(): Promise<void> {
  if (!visible.value || busy.value || waitingForSavedPassword.value) return;
  const connection = getSyncConnection();
  if (!connection) return;
  const panelAtStart = panelVersion;
  const endpointAtStart = endpointVersion;
  busyOperation.value = "test";
  try {
    await invoke<void>("plugin:record-sync|test_connection", { connection });
    if (isCurrentEndpoint(panelAtStart, endpointAtStart)) {
      persistEndpoint();
      showSnackbar.success("WebDAV 连接成功。");
    }
  } catch (error) {
    if (isCurrentEndpoint(panelAtStart, endpointAtStart)) {
      showSnackbar.error(
        describeFailure(error, "连接失败，请检查 WebDAV 地址、目录、账号和网络。"),
      );
    }
  } finally {
    busyOperation.value = null;
  }
}

function goToDirectoryStep(): void {
  if (!canContinue.value) return;
  step.value = 2;
}

function goBackToConnectionStep(): void {
  if (busy.value) return;
  step.value = 1;
}

function showPublishOutcome(outcome: PublishOutcome): void {
  publishedId.value = outcome.snapshotId;
  confirmationPending.value = !outcome.currentConfirmed;
  if (outcome.currentConfirmed) {
    publishText.value = "上传完成。可以在其他设备上拉取记录。";
    return;
  }
  const issue = outcome.currentIssue;
  const reason =
    issue === "conflict"
      ? "服务器拒绝更新最新快照"
      : issue === "auth"
        ? "没有权限更新最新快照"
        : "未能确认是否为最新快照";
  publishText.value = `历史快照已保存，${reason}。请记下快照 ID，可按 ID 拉取。`;
}

async function checkPublish(): Promise<void> {
  if (!visible.value || busy.value || waitingForSavedPassword.value) return;
  const snapshotId = publishedId.value;
  if (!snapshotId || !confirmationPending.value) return;
  const connection = getSyncConnection();
  if (!connection) return;
  const panelAtStart = panelVersion;
  const endpointAtStart = endpointVersion;
  const isCurrent = (): boolean =>
    isCurrentEndpoint(panelAtStart, endpointAtStart) && publishedId.value === snapshotId;
  busyOperation.value = "check";
  try {
    const { currentConfirmed } = await invoke<{ currentConfirmed: boolean }>(
      "plugin:record-sync|check_publish",
      { connection, snapshotId },
    );
    if (!isCurrent()) return;
    confirmationPending.value = !currentConfirmed;
    publishText.value = currentConfirmed
      ? "已确认是最新快照。可以在其他设备上拉取记录。"
      : "这份历史快照不是最新快照，仍可按 ID 拉取。";
  } catch (error) {
    if (isCurrent()) {
      publishText.value = `核对失败，未重新上传。${describeFailure(error, "请检查网络后重试。")}`;
    }
  } finally {
    busyOperation.value = null;
  }
}

/**
 * 仅在用户确认后采用所选高难类型的全部冲突，绑定已查看的来源和基线。
 * @since Beta v0.14.2
 */
async function adoptConflicts(): Promise<void> {
  if (!visible.value || busy.value || waitingForSavedPassword.value) return;
  const stats = pullStats.value;
  if (stats === null) return;
  const selected = adoptionOptions.value.filter((option) =>
    selectedAdoptionTypes.value.includes(option.table),
  );
  if (selected.length === 0) return;
  const connection = getSyncConnection();
  if (!connection) return;

  const { snapshotId, sha256 } = stats.source;
  const conflictBaselines: SyncConflictBaselines = {};
  for (const option of selected) conflictBaselines[option.table] = option.baseline;
  const scope = selected
    .map((option) => `${conflictTableLabel(option.table)} ${option.conflicts} 条`)
    .join("、");
  const panelAtStart = panelVersion;
  const endpointAtStart = endpointVersion;
  const historyAtStart = historyVersion;
  const selectionAtStart = selectedAdoptionTypes.value;
  const isCurrent = (): boolean =>
    isCurrentEndpoint(panelAtStart, endpointAtStart) &&
    historyVersion === historyAtStart &&
    pullStats.value === stats &&
    selectedAdoptionTypes.value === selectionAtStart;
  busyOperation.value = "adopt";
  try {
    const confirmed = await showDialog.checkF({
      title: "采用快照中的高难记录？",
      text: `将用快照 ${snapshotId} 中的记录，替换${scope}的全部冲突（含未展示的冲突）。可能换回较旧成绩，不按时间判断新旧。祈愿与未选类型保持不变。`,
      confirmLabel: "采用所选记录",
      cancelLabel: "取消",
    });
    if (!confirmed || !isCurrent()) return;
    persistEndpoint();
    await TGSqlite.getDB();
    if (!isCurrent()) return;
    const result = await invoke<SyncImportStats>("plugin:record-sync|pull", {
      connection,
      snapshotId,
      adoption: { sha256, conflictBaselines },
    });
    if (isCurrent()) {
      pullError.value = "";
      pullStats.value = result;
    }
  } catch (error) {
    if (!isCurrent()) return;
    resetResult("pull");
    const failure = describeFailure(error, "采用失败，请检查 WebDAV 配置、网络和数据。");
    pullError.value = failure.includes("请重新拉取")
      ? failure
      : `${failure} 请重新拉取后再选择并确认采用。`;
  } finally {
    busyOperation.value = null;
  }
}

/**
 * 通过已经确认的连接手动发布或拉取记录。
 * @since Beta v0.14.2
 * @param operation - 同步操作方向
 */
async function sync(operation: SyncOperation): Promise<void> {
  if (!visible.value || busy.value || waitingForSavedPassword.value) {
    return;
  }
  const connection = getSyncConnection();
  if (!connection) {
    resetResult(operation);
    return;
  }

  const panelAtStart = panelVersion;
  const endpointAtStart = endpointVersion;
  const historyAtStart = historyVersion;
  const isCurrent = (): boolean =>
    isCurrentEndpoint(panelAtStart, endpointAtStart) &&
    (operation !== "pull" || historyVersion === historyAtStart);
  const snapshotId = operation === "pull" ? historyId.value.trim() || null : null;
  busyOperation.value = operation;
  try {
    if (operation === "publish") {
      const confirmed = await showDialog.checkF({
        title: "上传本机记录？",
        text: "游戏 UID 和记录会保存到你指定的 WebDAV 目录。",
        confirmLabel: "确定",
      });
      if (!confirmed || !isCurrent()) return;
    }

    resetResult(operation);
    persistEndpoint();
    await TGSqlite.getDB();
    if (!isCurrent()) return;
    if (operation === "publish") {
      const outcome = await invoke<PublishOutcome>("plugin:record-sync|publish", { connection });
      if (isCurrent()) showPublishOutcome(outcome);
    } else {
      const stats = await invoke<SyncImportStats>("plugin:record-sync|pull", {
        connection,
        snapshotId,
        adoption: null,
      });
      if (isCurrent()) pullStats.value = stats;
    }
  } catch (error) {
    if (!isCurrent()) return;
    if (operation === "publish") publishText.value = describeFailure(error);
    else pullError.value = describeFailure(error);
  } finally {
    busyOperation.value = null;
  }
}
</script>

<style lang="scss" scoped>
.sync-content {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.sync-header {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 4px;
}

.sync-heading {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 4px;

  h2 {
    margin: 0;
    color: var(--common-text-title);
    font-family: var(--font-title);
    font-size: 20px;
    font-weight: normal;
    line-height: 26px;
  }

  p {
    margin: 0;
    color: var(--box-text-2);
    font-size: 12px;
    line-height: 16px;
  }
}

.sync-stepper {
  width: 100%;
  background: transparent;
  box-shadow: none;

  :deep(.v-stepper-header) {
    overflow: visible;
    min-height: 48px;
    padding: 0;
    box-shadow: none;
  }

  :deep(.v-stepper-item) {
    min-width: 0;
    flex: 1 1 0;
    flex-basis: 0;
    padding: 0 8px 4px;
  }

  :deep(.v-stepper-header .v-divider) {
    flex: 1 1 auto;
    margin: 12px 0 0;
  }

  :deep(.v-stepper-item__avatar.v-avatar) {
    background: var(--box-bg-2);
    color: var(--box-text-2);
  }

  :deep(.v-stepper-item--selected .v-stepper-item__avatar.v-avatar),
  :deep(.v-stepper-item--complete .v-stepper-item__avatar.v-avatar) {
    background: var(--tgc-od-orange);
    color: var(--app-page-bg);
  }

  :deep(.v-stepper-item__title) {
    color: var(--box-text-2);
    font-size: 12px;
    line-height: 16px;
  }

  :deep(.v-stepper-item--selected .v-stepper-item__title),
  :deep(.v-stepper-item--complete .v-stepper-item__title) {
    color: var(--common-text-title);
  }
}

.sync-remember {
  display: flex;
  justify-content: flex-end;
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

.sync-directory-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px 12px;
  grid-column: 2;
}

.sync-http {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.sync-warning,
.sync-result {
  margin: 0;
}

.sync-warning {
  color: var(--tgc-od-red);
}

.sync-adoption {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  padding: 0;
  border: 0;
  margin: 0;
  gap: 8px;
}

.sync-adoption-options {
  display: flex;
  flex-wrap: wrap;
  gap: 0 12px;
}

.sync-conflicts {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.sync-conflict-toggle {
  align-self: flex-start;
  padding: 8px 12px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 4px;
  color: var(--app-page-content);
  cursor: pointer;
  font-size: 14px;
  line-height: 20px;
}

.sync-conflict-toggle:focus-visible {
  outline: 2px solid currentcolor;
  outline-offset: 2px;
}

.sync-conflict-toggle:hover:not(:disabled),
.sync-conflict-toggle[aria-expanded="true"] {
  background: var(--box-bg-4);
}

.sync-conflict-list {
  display: grid;
  padding: 0;
  margin: 0;
  gap: 8px;
  list-style: none;
}

.sync-conflict-record {
  padding: 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
  color: var(--box-text-1);
  overflow-wrap: anywhere;
}

.sync-conflict-record h3 {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
  line-height: 22px;
}

.sync-conflict-meta {
  display: flex;
  flex-wrap: wrap;
  margin: 4px 0 8px;
  color: var(--box-text-4);
  font-size: 12px;
  gap: 4px 12px;
  line-height: 16px;
}

.sync-conflict-fields {
  width: 100%;
  border-collapse: collapse;
  font-size: 14px;
  line-height: 20px;
  table-layout: fixed;
}

.sync-conflict-fields th,
.sync-conflict-fields td {
  padding: 4px 8px;
  border-bottom: 1px solid var(--common-shadow-1);
  text-align: start;
  vertical-align: top;
}

.sync-conflict-fields thead {
  background: var(--box-bg-4);
}

.sync-conflict-hidden-value,
.sync-conflict-omitted {
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
}

.sync-conflict-omitted {
  margin: 8px 0 0;
}
</style>
