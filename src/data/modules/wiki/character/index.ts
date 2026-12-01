/**
 * WIKI 角色详情数据
 * @since Beta v0.14.2
 */

const avatarFiles = import.meta.glob("../../../WIKI/character/*.json");

/**
 * 传入角色id，获取对应 character/id.json 的内容，如果没有则返回 false
 * @since Beta v0.11.2
 * @param id - 角色id
 * @returns 角色数据或false
 */
export async function getWikiCharacterById(
  id: number,
): Promise<TGApp.App.Character.WikiItem | false> {
  const key = `../../../WIKI/character/${id}.json`;
  if (!(key in avatarFiles)) return false;
  try {
    const data = await avatarFiles[key]();
    if (data && typeof data === "object" && "default" in data) {
      return <TGApp.App.Character.WikiItem>data.default;
    } else {
      console.warn(`角色 ${id} 数据未找到或格式不正确`);
      return false;
    }
  } catch (error) {
    console.error(`获取角色 ${id} 数据失败:`, error);
    return false;
  }
}
