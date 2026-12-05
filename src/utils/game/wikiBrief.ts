/**
 * 角色/武器简要数据查询
 * @since Beta v0.14.2
 */

import staticDataEnum from "@enum/staticData.js";

import { AppCalendarData } from "@/data/modules/app/calendar.js";
import { AppCharacterData } from "@/data/modules/app/character.js";
import { AppWeaponData } from "@/data/modules/app/weapon.js";

/**
 * 根据 id 获取对应角色或武器，兼容缺少物品 ID 的历史祈愿记录。
 * @since Beta v0.14.2
 * @param id - 物品 ID
 * @returns 角色或武器数据，无匹配时返回 false
 */
export function getWikiBrief(
  id: number | string | null | undefined,
): TGApp.App.Character.WikiBriefInfo | TGApp.App.Weapon.WikiBriefInfo | false {
  if (id === null || id === undefined) return false;
  const find = AppCalendarData.find((i) => i.id.toString() === id.toString());
  if (find === undefined) return false;
  if (find.itemType === staticDataEnum.calendarItem.weapon) {
    return AppWeaponData.find((item) => item.id.toString() === id.toString()) ?? false;
  }
  return AppCharacterData.find((item) => item.id.toString() === id.toString()) ?? false;
}
