/**
 * WIKI 材料数据
 * @since Beta v0.14.2
 */

import wikiMaterial from "../../../WIKI/material/material.json" with { type: "json" };

/**
 * WIKI 材料数据
 * @since Beta v0.14.2
 */
export const WikiMaterialData: Array<TGApp.App.Material.WikiItem> = wikiMaterial;

const wikiMaterialMap: ReadonlyMap<number, TGApp.App.Material.WikiItem> = new Map(
  WikiMaterialData.map((material): [number, TGApp.App.Material.WikiItem] => [
    material.id,
    material,
  ]),
);

/**
 * 根据 ID 获取 WIKI 材料数据
 * @since Beta v0.11.2
 * @param id - 材料 ID
 * @returns 材料数据；未找到时为 undefined
 */
export function getWikiMaterialById(id: number): TGApp.App.Material.WikiItem | undefined {
  return wikiMaterialMap.get(id);
}
