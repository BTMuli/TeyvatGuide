/**
 * 高难挑战记录的安全文本解析
 * @since Beta v0.14.2
 */

const gameTerm = /\{LINK#([a-z0-9]{1,32})\}([\s\S]*?)\{\/LINK\}/gi;
const textEntities: ReadonlyMap<string, string> = new Map([
  ["amp", "&"],
  ["AMP", "&"],
  ["apos", "'"],
  ["bull", "•"],
  ["emsp", "\u2003"],
  ["ensp", "\u2002"],
  ["gt", ">"],
  ["GT", ">"],
  ["hellip", "…"],
  ["ldquo", "“"],
  ["lsquo", "‘"],
  ["lt", "<"],
  ["LT", "<"],
  ["mdash", "—"],
  ["middot", "·"],
  ["nbsp", "\u00a0"],
  ["ndash", "–"],
  ["quot", '"'],
  ["QUOT", '"'],
  ["rdquo", "”"],
  ["rsquo", "’"],
  ["thinsp", "\u2009"],
]);

/**
 * 只包含文本和受限颜色的展示片段
 * @since Beta v0.14.2
 */
export type SafeChallengeTextPart = {
  text: string;
  color: string | undefined;
};

/**
 * 将游戏颜色标记和换行解析为纯文本片段，不解析任意 HTML 或链接。
 * @since Beta v0.14.2
 * @param input - 不可信的挑战描述
 * @returns 可由 Vue 文本插值安全展示的片段
 */
export function parseSafeChallengeText(input: string): Array<SafeChallengeTextPart> {
  return parseSafeChallengeTerms(input, () => false).flatMap((group) => group.parts);
}

/**
 * 挑战说明中连续展示的一组片段，可对应一个内置词条。
 * @since Beta v0.14.2
 */
export type SafeChallengeTextGroup = {
  parts: Array<SafeChallengeTextPart>;
  termId?: string;
};

/**
 * 只保留能匹配内置词条的完整标记；未收录的词条仍按纯文本展示。
 * @since Beta v0.14.2
 * @param input - 不可信的挑战描述
 * @param isKnownTerm - 检查词条 ID 是否在应用内置词典中
 * @returns 同一词条对应一组相邻的文本片段
 */
export function parseSafeChallengeTerms(
  input: string,
  isKnownTerm: (id: string) => boolean,
): Array<SafeChallengeTextGroup> {
  const groups: Array<SafeChallengeTextGroup> = [];
  const colors: Array<string> = [];
  let offset = 0;

  /**
   * 添加保留颜色的文本组，不为没有可见内容的词条创建按钮。
   * @since Beta v0.14.2
   * @param text - 组内文字
   * @param termId - 可选的内置词条 ID
   */
  function append(text: string, termId?: string): void {
    const parts = parseColoredText(text, colors);
    if (parts.length === 0) return;
    groups.push({
      parts,
      termId: parts.some((part) => part.text.trim() !== "") ? termId : undefined,
    });
  }

  for (const match of input.matchAll(gameTerm)) {
    const [marker, id, label] = match;
    append(input.slice(offset, match.index));
    append(label, isKnownTerm(id) ? id : undefined);
    offset = match.index + marker.length;
  }
  append(input.slice(offset));
  return groups;
}

/**
 * 将常用实体和有效的数字字符引用解码一次，只用于最终的文本片段。
 * @since Beta v0.14.2
 * @param text - 已识别标记后的文本
 * @returns 不再参与标记解析的显示文字
 */
function decodeTextEntities(text: string): string {
  return text.replace(
    /&(#\d+|#[xX][0-9a-fA-F]+|[a-zA-Z][a-zA-Z0-9]*);/g,
    (match, entity: string) => {
      if (!entity.startsWith("#")) return textEntities.get(entity) ?? match;
      const hex = entity[1].toLowerCase() === "x";
      const code = Number.parseInt(entity.slice(hex ? 2 : 1), hex ? 16 : 10);
      if (code === 0 || code > 0x10ffff || (code >= 0xd800 && code <= 0xdfff)) return match;
      return String.fromCodePoint(code);
    },
  );
}

/**
 * 将游戏颜色和换行标记解析为文本，并延续相邻文本组的颜色。
 * @since Beta v0.14.2
 * @param input - 待解析的文本
 * @param colors - 当前颜色栈
 * @returns 可安全插值的文本片段
 */
function parseColoredText(input: string, colors: Array<string>): Array<SafeChallengeTextPart> {
  const parts: Array<SafeChallengeTextPart> = [];
  const buffer: Array<string> = [];
  const tokens =
    /<color=(#(?:[0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8}))>|<\/color>|<br\s*\/?>|\\r(?:\\n)?|\\n|\r\n?|\n/gi;
  let offset = 0;

  /**
   * 将当前颜色下的文本写入结果
   * @since Beta v0.14.2
   */
  function flush(): void {
    const text = buffer.join("");
    buffer.length = 0;
    if (text === "") return;
    parts.push({ text: decodeTextEntities(text), color: colors.at(-1) });
  }

  for (const match of input.matchAll(tokens)) {
    buffer.push(input.slice(offset, match.index));
    const token = match[0];
    if (match[1] !== undefined) {
      flush();
      colors.push(match[1]);
    } else if (token.toLowerCase() === "</color>") {
      if (colors.length > 0) {
        flush();
        colors.pop();
      } else {
        buffer.push(token);
      }
    } else {
      buffer.push("\n");
    }
    offset = match.index + token.length;
  }
  buffer.push(input.slice(offset));
  flush();
  return parts;
}
