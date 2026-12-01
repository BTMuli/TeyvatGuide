/**
 * WIKI 武器成长数据
 * @since Beta v0.14.2
 */

import wikiWeaponCurve from "../../../WIKI/weapon/curve.json" with { type: "json" };
import wikiWeaponPromote from "../../../WIKI/weapon/promote.json" with { type: "json" };

/**
 * 武器突破成长数据
 * @since Beta v0.14.2
 */
export const wwPromote: TGApp.App.Weapon.WeaponPromote = wikiWeaponPromote;

/**
 * 武器成长曲线数据
 * @since Beta v0.14.2
 */
export const wwCurve: TGApp.App.Weapon.WeaponCurve = wikiWeaponCurve;
