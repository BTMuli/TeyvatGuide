/**
 * 应用更新日志解析工具
 * @since Beta v0.14.2
 */

/**
 * 更新日志版本段
 * @since Beta v0.14.2
 */
type ChangelogSection = {
  version: string;
  url?: string;
  date: string;
  entries: Array<string>;
};

const versionPattern = /^(?:v)?(\d+)\.(\d+)\.(\d+)$/;
const headingPattern =
  /^##\s+(?:\[(v?\d+\.\d+\.\d+)\]\(([^)\s]+)\)|(v?\d+\.\d+\.\d+))(?:\s+\(([^)]+)\))?/;

/**
 * 解析 CHANGELOG 的二级版本段。
 * @since Beta v0.14.2
 * @param content - Markdown 更新日志
 * @returns 版本段列表
 */
export function parseChangelog(content: string): Array<ChangelogSection> {
  const sections: Array<ChangelogSection> = [];
  let current: ChangelogSection | null = null;

  for (const line of content.replaceAll("\r", "").split("\n")) {
    const heading = line.match(headingPattern);
    if (heading !== null) {
      current = {
        version: normalizeVersion(heading[1] ?? heading[3]),
        ...(heading[2] === undefined ? {} : { url: heading[2] }),
        date: heading[4] ?? "",
        entries: [],
      };
      sections.push(current);
      continue;
    }
    const entry = line.match(/^\s*-\s+(.+)$/);
    if (entry !== null && current !== null) current.entries.push(entry[1].trim());
  }

  return sections;
}

/**
 * 比较两个语义版本。
 * @since Beta v0.14.2
 * @param left - 左侧版本
 * @param right - 右侧版本
 * @returns 左侧小于、等于或大于右侧时分别返回 -1、0、1；版本无效时返回 null
 */
export function compareAppVersions(left: string, right: string): number | null {
  const leftParts = parseVersion(left);
  const rightParts = parseVersion(right);
  if (leftParts === null || rightParts === null) return null;

  for (let index = 0; index < leftParts.length; index += 1) {
    if (leftParts[index] < rightParts[index]) return -1;
    if (leftParts[index] > rightParts[index]) return 1;
  }
  return 0;
}

/**
 * 统一版本前缀。
 * @since Beta v0.14.2
 * @param version - 版本文本
 * @returns 不带 v 前缀的版本
 */
function normalizeVersion(version: string): string {
  return version.startsWith("v") ? version.slice(1) : version;
}

/**
 * 解析语义版本数字。
 * @since Beta v0.14.2
 * @param version - 版本文本
 * @returns 版本数字或 null
 */
function parseVersion(version: string): Array<number> | null {
  const match = versionPattern.exec(version.trim());
  if (match === null) return null;
  return [Number(match[1]), Number(match[2]), Number(match[3])];
}
