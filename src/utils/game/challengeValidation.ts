/**
 * 胡桃导入、危战存档与备份共用的字段校验。
 * @since Beta v0.14.2
 */

import { isRecord } from "@utils/common/typeGuards.js";

/**
 * 校验上场队伍中的角色。
 * @since Beta v0.14.2
 * @param value - 待校验数据
 * @returns 是否符合记录结构
 */
function isChallengeTeam(value: unknown): boolean {
  return (
    isRecord(value) &&
    typeof value.avatar_id === "number" &&
    typeof value.name === "string" &&
    typeof value.element === "string" &&
    typeof value.image === "string" &&
    typeof value.level === "number" &&
    typeof value.rarity === "number" &&
    typeof value.rank === "number"
  );
}

/**
 * 校验最佳角色及其输出。
 * @since Beta v0.14.2
 * @param value - 待校验数据
 * @returns 是否符合记录结构
 */
function isChallengeAvatar(value: unknown): boolean {
  return (
    isRecord(value) &&
    typeof value.avatar_id === "number" &&
    typeof value.side_icon === "string" &&
    typeof value.dps === "string" &&
    typeof value.type === "number"
  );
}

/**
 * 校验怪物及标签。
 * @since Beta v0.14.2
 * @param value - 待校验数据
 * @returns 是否符合记录结构
 */
function isChallengeMonster(value: unknown): boolean {
  return (
    isRecord(value) &&
    typeof value.name === "string" &&
    typeof value.level === "number" &&
    typeof value.icon === "string" &&
    Array.isArray(value.desc) &&
    value.desc.every((item) => typeof item === "string") &&
    Array.isArray(value.tags) &&
    value.tags.every(
      (item) => isRecord(item) && typeof item.type === "string" && typeof item.desc === "string",
    ) &&
    typeof value.monster_id === "number"
  );
}

/**
 * 校验单场挑战记录。
 * @since Beta v0.14.2
 * @param value - 待校验数据
 * @returns 是否符合记录结构
 */
function isChallengeData(value: unknown): boolean {
  return (
    isRecord(value) &&
    typeof value.name === "string" &&
    typeof value.second === "number" &&
    Array.isArray(value.teams) &&
    value.teams.every(isChallengeTeam) &&
    Array.isArray(value.best_avatar) &&
    value.best_avatar.every(isChallengeAvatar) &&
    isChallengeMonster(value.monster)
  );
}

/**
 * 校验挑战数据结构，兼容无数据时缺失的 best 字段。
 * @since Beta v0.14.2
 * @param value - 待校验数据
 * @returns 是否为挑战数据
 */
export function isChallenge(value: unknown): value is TGApp.Game.Challenge.Challenge {
  if (!isRecord(value) || !Array.isArray(value.challenge)) return false;
  if (typeof value.has_data !== "boolean") return false;
  const best = value.best;
  if (best !== null && best !== undefined) {
    if (
      !isRecord(best) ||
      typeof best.difficulty !== "number" ||
      typeof best.second !== "number" ||
      typeof best.icon !== "string"
    ) {
      return false;
    }
  }
  return value.challenge.every(isChallengeData);
}

/**
 * 校验赋光之人，历史记录可能没有侧边图标。
 * @since Beta v0.14.2
 * @param value - 待校验数据
 * @returns 是否符合记录结构
 */
export function isChallengeBlings(value: unknown): value is TGApp.Game.Challenge.ChallengeBlings {
  return (
    Array.isArray(value) &&
    value.every(
      (item) =>
        isRecord(item) &&
        typeof item.avatar_id === "number" &&
        typeof item.name === "string" &&
        typeof item.element === "string" &&
        typeof item.image === "string" &&
        (item.side_icon == null || typeof item.side_icon === "string") &&
        typeof item.rarity === "number" &&
        typeof item.is_plus === "boolean",
    )
  );
}

/**
 * 兼容历史幽境危战记录中的数字字段。
 * @since Beta v0.14.2
 * @param value - 已解析的挑战数据
 * @returns 兼容当前结构的挑战数据副本
 */
export function normalizeLegacyChallengeValues(value: unknown): unknown {
  if (!isRecord(value) || !Array.isArray(value.challenge)) return value;
  return {
    ...value,
    challenge: value.challenge.map((item) => {
      if (!isRecord(item)) return item;
      const bestAvatar = Array.isArray(item.best_avatar)
        ? item.best_avatar.map((avatar) => {
            if (
              !isRecord(avatar) ||
              typeof avatar.dps !== "number" ||
              !Number.isFinite(avatar.dps)
            ) {
              return avatar;
            }
            return { ...avatar, dps: String(avatar.dps) };
          })
        : item.best_avatar;
      const monster = isRecord(item.monster) ? item.monster : undefined;
      const tags =
        monster && Array.isArray(monster.tags)
          ? monster.tags.map((tag) => {
              if (!isRecord(tag) || typeof tag.type !== "number" || !Number.isFinite(tag.type)) {
                return tag;
              }
              return { ...tag, type: String(tag.type) };
            })
          : monster?.tags;
      return {
        ...item,
        best_avatar: bestAvatar,
        ...(monster === undefined || tags === undefined ? {} : { monster: { ...monster, tags } }),
      };
    }),
  };
}
