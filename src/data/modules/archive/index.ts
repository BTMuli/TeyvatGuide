/**
 * 归档数据
 * @since Beta v0.14.2
 */

import arcBirCalendar from "../../archive/birth_calendar.json" with { type: "json" };
import arcBirDraw from "../../archive/birth_draw.json" with { type: "json" };
import arcBirRole from "../../archive/birth_role.json" with { type: "json" };

/**
 * 生日日历数据
 * @since Beta v0.14.2
 */
export const ArcBirCalendar: TGApp.Archive.Birth.CalendarData = arcBirCalendar;

/**
 * 生日抽取数据
 * @since Beta v0.14.2
 */
export const ArcBirDraw: Array<TGApp.Archive.Birth.DrawItem> = arcBirDraw;

/**
 * 生日角色数据
 * @since Beta v0.14.2
 */
export const ArcBirRole: Array<TGApp.Archive.Birth.RoleItem> = arcBirRole;
