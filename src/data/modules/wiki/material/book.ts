/**
 * WIKI 书籍数据
 * @since Beta v0.14.2
 */

import wikiBook from "../../../WIKI/material/books.json" with { type: "json" };

/**
 * WIKI 书籍数据
 * @since Beta v0.14.2
 */
export const WikiBookData: Array<TGApp.App.Material.WikiBook> = wikiBook;

const wikiBookMap: ReadonlyMap<number, TGApp.App.Material.WikiBook> = new Map(
  WikiBookData.map((book): [number, TGApp.App.Material.WikiBook] => [book.id, book]),
);

/**
 * 根据 ID 获取 WIKI 书籍数据
 * @since Beta v0.11.2
 * @param id - 书籍 ID
 * @returns 书籍数据；未找到时为 undefined
 */
export function getWikiBookById(id: number): TGApp.App.Material.WikiBook | undefined {
  return wikiBookMap.get(id);
}
