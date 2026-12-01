/**
 * 角色/武器简要数据查询
 * @since Beta v0.14.2
 */

import staticDataEnum from "@enum/staticData.js";

import { AppCalendarData } from "@/data/modules/app/calendar.js";
import { AppCharacterData } from "@/data/modules/app/character.js";
import { AppWeaponData } from "@/data/modules/app/weapon.js";

/**
 * 根据id获取对应角色/武器数据
 * @since Beta v0.9.1
 * @param id - id
 * @returns 角色/武器数据
 */
export function getWikiBrief(
  id: number | string,
): TGApp.App.Character.WikiBriefInfo | TGApp.App.Weapon.WikiBriefInfo | false {
  const find = AppCalendarData.find((i) => i.id.toString() === id.toString());
  if (find === undefined) return false;
  if (find.itemType === staticDataEnum.calendarItem.weapon) {
    return AppWeaponData.find((item) => item.id.toString() === id.toString()) ?? false;
  }
  return AppCharacterData.find((item) => item.id.toString() === id.toString()) ?? false;
}
