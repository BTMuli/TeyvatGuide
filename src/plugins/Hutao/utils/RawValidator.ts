/**
 * 胡桃原始数据验证器
 * @since Beta v0.14.2
 */

import showSnackbar from "@comp/func/snackbar.js";
import { isRecord } from "@utils/common/typeGuards.js";
import {
  isChallenge,
  isChallengeBlings,
  normalizeLegacyChallengeValues,
} from "@utils/game/challengeValidation.js";
import Ajv from "ajv";
import type { ErrorObject, ValidateFunction } from "ajv";

import AbyssJson from "../schema/abyss.json" with { type: "json" };
import ChallengeJson from "../schema/challenge.json" with { type: "json" };
import CombatJson from "../schema/combat.json" with { type: "json" };

const ajv = new Ajv.Ajv({ allErrors: true, strictTypes: false });

const AbyssValidate = ajv.compile<TGApp.Plugins.Hutao.Abyss.ImportData>(AbyssJson);
const ChallengeValidate = ajv.compile<TGApp.Plugins.Hutao.Challenge.ImportData>(ChallengeJson);
const CombatValidate = ajv.compile<TGApp.Plugins.Hutao.Combat.ImportData>(CombatJson);

/**
 * 生成包含数组记录索引的校验路径。
 * @since Beta v0.12.4
 * @param error - Ajv 校验错误
 * @param index - 可选的零基记录索引
 * @returns JSON 实例路径或 schema 路径
 */
function issuePath(error: ErrorObject, index?: number): string {
  const path = error.instancePath || error.schemaPath || "/";
  if (index === undefined) return path;
  return path.startsWith("/") ? `/${index}${path}` : `/${index} (${path})`;
}

/**
 * 将 Ajv 校验错误转换为结构化问题。
 * @since Beta v0.12.4
 * @param errors - Ajv 校验错误列表
 * @param index - 可选的零基记录索引
 * @returns 包含记录索引与字段路径的问题列表
 */
function toIssues(
  errors: Array<ErrorObject> | null | undefined,
  index?: number,
): Array<TGApp.Plugins.Hutao.Import.ValidationIssue> {
  if (!errors || errors.length === 0) {
    return [
      {
        index,
        path: index === undefined ? "/" : `/${index}`,
        message: "数据格式错误",
      },
    ];
  }
  return errors.map((error) => ({
    index,
    keyword: error.keyword,
    message: error.message || "数据格式错误",
    path: issuePath(error, index),
  }));
}

/**
 * 在写入前按存档读取规则转换旧版数字字段，并检查危战明细。
 * @since Beta v0.14.2
 * @param record - 通过外层结构校验的危战记录
 * @param index - 记录索引
 * @param issues - 文件校验问题
 * @returns 完成转换的记录
 */
function prepareChallenge(
  record: TGApp.Plugins.Hutao.Challenge.ImportData,
  index: number,
  issues: Array<TGApp.Plugins.Hutao.Import.ValidationIssue>,
): TGApp.Plugins.Hutao.Challenge.ImportData {
  const data = { ...record.data };
  for (const field of <const>["single", "mp"]) {
    const battle = normalizeLegacyChallengeValues(data[field]);
    if (isChallenge(battle)) {
      data[field] = battle;
    } else {
      issues.push({
        index,
        path: `/${index}/data/${field}/challenge`,
        message: "挑战明细格式错误",
      });
    }
  }
  if (!isChallengeBlings(data.blings)) {
    issues.push({ index, path: `/${index}/data/blings`, message: "赋光之人数据格式错误" });
  }
  return { ...record, data };
}

/**
 * 完整校验数组中的每条记录，汇总错误后统一返回。
 * @since Beta v0.14.2
 * @typeParam T - 校验通过的数据类型
 * @param data - 待校验的文件数据
 * @param validator - 单条记录的类型校验器
 * @param scheduleId - 实际入库的期次
 * @param prepare - 可选的明细校验与转换
 * @returns 校验通过的记录数组或全部校验问题
 */
function validateArray<T extends { uid: string; schedule_id: number }>(
  data: unknown,
  validator: ValidateFunction<T>,
  scheduleId: (record: T) => number | string,
  prepare?: (
    record: T,
    index: number,
    issues: Array<TGApp.Plugins.Hutao.Import.ValidationIssue>,
  ) => T,
): TGApp.Plugins.Hutao.Import.ValidationResult<Array<T>> {
  if (!Array.isArray(data)) {
    return {
      valid: false,
      issues: [
        {
          path: "/",
          message: "文件数据必须是数组",
        },
      ],
    };
  }

  const values: Array<unknown> = data;
  const records: Array<T> = [];
  const issues: Array<TGApp.Plugins.Hutao.Import.ValidationIssue> = [];
  for (let index = 0; index < values.length; index += 1) {
    const raw = values[index];
    const value =
      isRecord(raw) && Number.isSafeInteger(raw.uid) ? { ...raw, uid: String(raw.uid) } : raw;
    if (!validator(value)) {
      issues.push(...toIssues(validator.errors, index));
      continue;
    }
    if (
      !Number.isSafeInteger(value.schedule_id) ||
      value.schedule_id !== Number(scheduleId(value))
    ) {
      issues.push({
        index,
        path: `/${index}/schedule_id`,
        message: "期次无效或与战绩内的期次不一致",
      });
    }
    records.push(prepare ? prepare(value, index, issues) : value);
  }
  if (issues.length > 0) return { valid: false, issues };
  return { valid: true, data: records, issues: [] };
}

/**
 * 验证深渊导入数据，不产生全局提示。
 * @since Beta v0.14.2
 * @param data - 待验证的数据
 * @returns 结构化校验结果
 */
function validateAbyssImport(
  data: unknown,
): TGApp.Plugins.Hutao.Import.ValidationResult<Array<TGApp.Plugins.Hutao.Abyss.ImportData>> {
  return validateArray(data, AbyssValidate, (record) => record.data.schedule_id);
}

/**
 * 验证危战导入数据，不产生全局提示。
 * @since Beta v0.14.2
 * @param data - 待验证的数据
 * @returns 结构化校验结果
 */
function validateChallengeImport(
  data: unknown,
): TGApp.Plugins.Hutao.Import.ValidationResult<Array<TGApp.Plugins.Hutao.Challenge.ImportData>> {
  return validateArray(
    data,
    ChallengeValidate,
    (record) => record.data.schedule.schedule_id,
    prepareChallenge,
  );
}

/**
 * 验证剧诗导入数据，不产生全局提示。
 * @since Beta v0.14.2
 * @param data - 待验证的数据
 * @returns 结构化校验结果
 */
function validateCombatImport(
  data: unknown,
): TGApp.Plugins.Hutao.Import.ValidationResult<Array<TGApp.Plugins.Hutao.Combat.ImportData>> {
  return validateArray(data, CombatValidate, (record) => record.data.schedule.schedule_id);
}

/**
 * 根据数据类型验证胡桃导入文件，不产生全局提示。
 * @since Beta v0.12.4
 * @param type - 数据类型
 * @param data - 待验证的数据
 * @returns 结构化校验结果
 */
function validateImport(
  type: "abyss",
  data: unknown,
): TGApp.Plugins.Hutao.Import.ValidationResult<Array<TGApp.Plugins.Hutao.Abyss.ImportData>>;
function validateImport(
  type: "combat",
  data: unknown,
): TGApp.Plugins.Hutao.Import.ValidationResult<Array<TGApp.Plugins.Hutao.Combat.ImportData>>;
function validateImport(
  type: "challenge",
  data: unknown,
): TGApp.Plugins.Hutao.Import.ValidationResult<Array<TGApp.Plugins.Hutao.Challenge.ImportData>>;
function validateImport(
  type: TGApp.Plugins.Hutao.Import.Type,
  data: unknown,
): TGApp.Plugins.Hutao.Import.ValidationResult<
  | Array<TGApp.Plugins.Hutao.Abyss.ImportData>
  | Array<TGApp.Plugins.Hutao.Combat.ImportData>
  | Array<TGApp.Plugins.Hutao.Challenge.ImportData>
>;
function validateImport(
  type: TGApp.Plugins.Hutao.Import.Type,
  data: unknown,
): TGApp.Plugins.Hutao.Import.ValidationResult<
  | Array<TGApp.Plugins.Hutao.Abyss.ImportData>
  | Array<TGApp.Plugins.Hutao.Combat.ImportData>
  | Array<TGApp.Plugins.Hutao.Challenge.ImportData>
> {
  switch (type) {
    case "abyss":
      return validateAbyssImport(data);
    case "combat":
      return validateCombatImport(data);
    case "challenge":
      return validateChallengeImport(data);
  }
}

/**
 * 旧版类型守卫成功时回填规范化的记录，失败时保留原数组并报告问题。
 * @since Beta v0.14.2
 * @param data - 旧版调用方传入的数组
 * @param label - 数据类型的中文名称
 * @param result - 结构化校验结果
 */
function applyLegacyResult(
  data: unknown,
  label: string,
  result: TGApp.Plugins.Hutao.Import.ValidationResult<Array<unknown>>,
): void {
  if (result.valid) {
    if (Array.isArray(data)) {
      result.data.forEach((record, index) => {
        if (record !== data[index]) data[index] = record;
      });
    }
    return;
  }
  const issue = result.issues[0];
  console.error(result.issues);
  showSnackbar.error(`${label}数据验证失败：${issue.path} ${issue.message}`);
}

/**
 * 验证旧版深渊数据数组并保留布尔类型守卫兼容性。
 * @since Beta v0.14.2
 * @param data - 待验证的数据
 * @returns 验证是否通过（类型收束）
 */
function verifyAbyssArray(data: unknown): data is Array<TGApp.Plugins.Hutao.Abyss.ImportData> {
  const result = validateAbyssImport(data);
  applyLegacyResult(data, "深渊", result);
  return result.valid;
}

/**
 * 验证旧版危战数据数组并保留布尔类型守卫兼容性。
 * @since Beta v0.14.2
 * @param data - 待验证的数据
 * @returns 验证是否通过（类型收束）
 */
function verifyChallengeArray(
  data: unknown,
): data is Array<TGApp.Plugins.Hutao.Challenge.ImportData> {
  const result = validateChallengeImport(data);
  applyLegacyResult(data, "危战", result);
  return result.valid;
}

/**
 * 验证旧版剧诗数据数组并保留布尔类型守卫兼容性。
 * @since Beta v0.14.2
 * @param data - 待验证的数据
 * @returns 验证是否通过（类型收束）
 */
function verifyCombatArray(data: unknown): data is Array<TGApp.Plugins.Hutao.Combat.ImportData> {
  const result = validateCombatImport(data);
  applyLegacyResult(data, "剧诗", result);
  return result.valid;
}

/**
 * 胡桃原始数据校验入口。
 * @since Beta v0.12.4
 */
const HutaoValid = {
  validateAbyssImport,
  validateCombatImport,
  validateChallengeImport,
  validateImport,
  /** 深渊数据验证 */
  abyss: verifyAbyssArray,
  /** 危战数据验证 */
  challenge: verifyChallengeArray,
  /** 剧诗数据验证 */
  combat: verifyCombatArray,
};

export default HutaoValid;
