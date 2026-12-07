<template>
  <TopOverlay
    v-model="visible"
    :closeDisabled="busy"
    :contentMaxHeight="conflictsExpanded ? 'min(640px, calc(100vh - 160px))' : undefined"
    :showShare="false"
    :titleId
    closeAriaLabel="关闭跨设备同步"
    panelWidth="560px"
  >
    <template #header>
      <h2 :id="titleId">跨设备同步</h2>
    </template>

    <div class="sync-content">
      <p class="sync-description">
        <span v-if="syncAvailable">
          上传本机的原神祈愿、深渊、剧诗与危战记录，不含颂愿或登录信息。
        </span>
        普通拉取只导入本机缺少的祈愿与高难记录，不覆盖冲突，也不同步删除。
      </p>
      <v-text-field
        v-model="address"
        :disabled="busy"
        autocomplete="off"
        density="compact"
        label="WebDAV 目录地址"
        placeholder="https://example.com/dav/"
        variant="outlined"
      />
      <v-text-field
        v-model="username"
        :disabled="busy"
        autocomplete="username"
        density="compact"
        label="WebDAV 用户名"
        variant="outlined"
      />
      <v-text-field
        v-model="password"
        :disabled="busy"
        :hint="credentialHint"
        autocomplete="off"
        density="compact"
        label="WebDAV 密码"
        persistentHint
        type="password"
        variant="outlined"
      />
      <div v-if="canOfferCredentialSave || canForgetCredential" class="sync-credential-actions">
        <v-btn
          v-if="canOfferCredentialSave"
          :disabled="busy || !canSaveCredential"
          :loading="busyOperation === 'save'"
          size="small"
          type="button"
          variant="outlined"
          @click="saveCredential"
        >
          {{ credentialStatus?.saved ? "替换本机已保存的密码" : "仅在本机安全记住密码" }}
        </v-btn>
        <v-btn
          v-if="canForgetCredential"
          :disabled="busy"
          :loading="busyOperation === 'forget'"
          size="small"
          type="button"
          variant="text"
          @click="forgetCredential"
        >
          忘记本机密码
        </v-btn>
      </div>
      <v-checkbox
        v-if="isHttp"
        v-model="unsafeHttp"
        :disabled="busy"
        density="compact"
        hide-details
        label="允许使用未加密的 HTTP"
      />
      <p v-if="isHttp" class="sync-warning">
        HTTP 会明文传输账号、密码和记录，仅应在可信网络中使用。
      </p>
      <v-text-field
        v-model="historyId"
        :aria-label="HistoryIdLabel"
        :disabled="busy"
        :label="HistoryIdLabel"
        autocomplete="off"
        density="compact"
        placeholder="留空使用最新快照"
        variant="outlined"
      />
      <div v-if="publishText || pullStatusText" role="status">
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
      <fieldset v-if="adoptionOptions.length > 0" class="sync-adoption">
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
      <div v-if="conflictDetails.length > 0 || omittedConflicts > 0" class="sync-conflicts">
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

    <template #footer>
      <v-btn :disabled="busy" type="button" variant="text" @click="visible = false">关闭</v-btn>
      <v-btn
        :disabled="busy || waitingForSavedPassword"
        :loading="busyOperation === 'pull'"
        :variant="syncAvailable ? 'outlined' : 'flat'"
        type="button"
        @click="sync('pull')"
      >
        拉取记录
      </v-btn>
      <v-btn
        v-if="syncAvailable"
        :disabled="busy || waitingForSavedPassword"
        :loading="busyOperation === 'publish'"
        type="button"
        variant="flat"
        @click="sync('publish')"
      >
        上传记录
      </v-btn>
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
import { platform } from "@tauri-apps/plugin-os";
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
const UsernameKey = "teyvatGuideSyncUsername";
const HistoryIdLabel = "历史快照 ID（仅拉取，可选）";
const visible = defineModel<boolean>({ default: false });
const titleId = useId();
const conflictDetailsId = useId();
const syncAvailable = computed<boolean>(() => ["windows", "macos"].includes(platform()));
const appStore = useAppStore();
const address = ref<string>(localStorage.getItem(AddressKey) ?? "");
const username = ref<string>(localStorage.getItem(UsernameKey) ?? "");
const password = ref<string>("");
const historyId = ref<string>("");
const unsafeHttp = ref<boolean>(false);
const busyOperation = ref<SyncOperation | "save" | "forget" | "check" | "adopt" | null>(null);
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
  if (!syncAvailable.value || stats === null) return [];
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
const isHttp = computed<boolean>(() => address.value.trim().toLowerCase().startsWith("http://"));
const canUseEndpoint = computed<boolean>(
  () =>
    syncSettings.value !== null && (syncSettings.value.protocol === "https:" || unsafeHttp.value),
);
const canOfferCredentialSave = computed<boolean>(() => credentialStatus.value?.available === true);
const passwordBytes = computed<number>(() => new TextEncoder().encode(password.value).length);
const canSaveCredential = computed<boolean>(() => {
  const status = credentialStatus.value;
  return (
    status?.available === true &&
    canUseEndpoint.value &&
    passwordBytes.value > 0 &&
    passwordBytes.value <= status.maxPasswordBytes
  );
});
const canForgetCredential = computed<boolean>(() => credentialStatus.value?.hasSaved === true);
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
      : "本机已记住其他目录或账号的密码，请手动输入。";
  }
  return "";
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
  [address, username],
  ([currentAddress], [previousAddress]) => {
    endpointVersion += 1;
    resetResult();
    // 目录或账号改变后，手输密码不能用于新的连接。
    password.value = "";
    if (currentAddress !== previousAddress) unsafeHttp.value = false;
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

function getSettings(): SyncSettings | null {
  const value = address.value.trim();
  const account = username.value.trim();
  try {
    const parsed = new URL(value);
    const { protocol } = parsed;
    if (
      (protocol !== "http:" && protocol !== "https:") ||
      parsed.username ||
      parsed.password ||
      parsed.search ||
      parsed.hash ||
      !account
    ) {
      return null;
    }
    return { address: value, username: account, protocol };
  } catch {
    return null;
  }
}

function persistEndpoint(settings: SyncEndpoint): void {
  localStorage.setItem(AddressKey, settings.address);
  localStorage.setItem(UsernameKey, settings.username);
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
    if (endpointVersion === endpointAtStart) persistEndpoint(settings);
    if (isCurrentEndpoint(panelAtStart, endpointAtStart)) {
      showSnackbar.success("已在本机安全记住密码。");
    }
  } catch (error) {
    if (isCurrentEndpoint(panelAtStart, endpointAtStart)) {
      if (saved) {
        showSnackbar.warn("密码已保存，但未能记住 WebDAV 地址和用户名。");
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
  if (!visible.value || busy.value || !canForgetCredential.value) return;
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
    showSnackbar.error("请检查 WebDAV 地址、用户名和 HTTP 安全选项。");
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
  if (!visible.value || !syncAvailable.value || busy.value || waitingForSavedPassword.value) return;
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
  if (!visible.value || busy.value || waitingForSavedPassword.value || !syncAvailable.value) return;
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
    persistEndpoint(connection);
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
  if (!visible.value || busy.value || waitingForSavedPassword.value || !syncAvailable.value) {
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
    persistEndpoint(connection);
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

.sync-description,
.sync-warning,
.sync-result {
  margin: 0;
}

.sync-credential-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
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
