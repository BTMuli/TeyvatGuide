/**
 * WebDAV 同步地址与输入校验工具。
 * @since Beta v0.14.2
 */

const utf8 = new TextEncoder();

/** 路径段必须能原样往返 URL 编码，规则与 WebDAV 目录解析一致。 @since Beta v0.14.2 */
function validPathSegment(segment: string): boolean {
  return (
    segment !== "" &&
    segment !== "." &&
    segment !== ".." &&
    !/[/\\;]/.test(segment) &&
    !/%[0-9a-f]{2}/i.test(segment) &&
    !/[\p{Cc}\p{Cs}]/u.test(segment)
  );
}

/**
 * 校验 WebDAV 地址，拒绝账号、查询、片段和非 HTTP(S) 协议。
 * @since Beta v0.14.2
 * @param value - 原始输入
 * @returns 解析后的地址；无效时返回 null
 */
export function parseBaseAddress(value: string): URL | null {
  const text = value.trim();
  const authority = /^https?:\/\/([^/]+)/i.exec(text)?.[1];
  if (
    !authority ||
    authority.includes("@") ||
    text.includes("\\") ||
    text.includes("?") ||
    text.includes("#") ||
    hasControlChars(value) ||
    /\p{Cs}/u.test(text) ||
    utf8.encode(text).length > 4096
  )
    return null;
  try {
    const url = new URL(text);
    if (
      (url.protocol !== "http:" && url.protocol !== "https:") ||
      url.hostname === "" ||
      url.username !== "" ||
      url.password !== "" ||
      url.search !== "" ||
      url.hash !== "" ||
      !validBasePath(text)
    ) {
      return null;
    }
    return url;
  } catch {
    return null;
  }
}

/**
 * 拆分目录为单一路径段，拒绝越级、空段和 URL 结构字符。
 * @since Beta v0.14.2
 * @param value - 原始目录
 * @returns 路径段；空目录返回空数组，无效时返回 null
 */
export function parseDirectory(value: string): Array<string> | null {
  const text = value.trim();
  if (hasControlChars(value)) return null;
  if (text === "") return [];
  if (text.length > 2048 || text.includes("\\") || text.includes("?") || text.includes("#")) {
    return null;
  }
  const trimmed = text.replace(/^\/+|\/+$/g, "");
  if (trimmed === "") return [];
  const segments = trimmed.split("/");
  return segments.every(validPathSegment) ? segments : null;
}

/**
 * 判断文本是否包含控制字符。
 * @since Beta v0.14.2
 * @param value - 待检查文本
 * @returns 是否包含控制字符
 */
export function hasControlChars(value: string): boolean {
  for (const character of value) {
    const code = character.codePointAt(0);
    if (code !== undefined && (code < 0x20 || code === 0x7f)) return true;
  }
  return false;
}

/**
 * 判断 WebDAV 用户名是否符合后端约束。
 * @since Beta v0.14.2
 * @param value - 去除首尾空白后的用户名
 * @returns 是否有效
 */
export function isValidUsername(value: string): boolean {
  return (
    value.length > 0 &&
    utf8.encode(value).length <= 1024 &&
    !value.includes(":") &&
    !hasControlChars(value) &&
    !/\p{Cs}/u.test(value)
  );
}

/**
 * 判断目标地址是否位于凭据绑定地址的路径范围内。
 * @since Beta v0.14.2
 * @param root - 凭据绑定的根地址
 * @param target - 待访问的目标地址
 * @returns 目标地址是否在根地址范围内
 */
export function isAddressInScope(root: string, target: string): boolean {
  const rootUrl = parseBaseAddress(root);
  const targetUrl = parseBaseAddress(target);
  if (rootUrl === null || targetUrl === null) return false;
  if (root === target) return true;
  if (rootUrl.origin !== targetUrl.origin) return false;
  const rootSegments = rootUrl.pathname.split("/").filter(Boolean);
  const targetSegments = targetUrl.pathname.split("/").filter(Boolean);
  return (
    rootSegments.length <= targetSegments.length &&
    rootSegments.every((segment, index) => segment === targetSegments[index])
  );
}

/**
 * 把 WebDAV 地址与目录合成为后端使用的完整目录 URL。
 * @since Beta v0.14.2
 * @param address - WebDAV 基础地址
 * @param path - 相对目录，默认使用地址根目录
 * @param selectedPath - 上次选择的原始相对路径，只复用与显示名称一致的前缀
 * @returns 合法目标；地址或目录无效时返回 null
 */
export function composeWebdavEndpoint(
  address: string,
  path: string,
  selectedPath = "",
): TGApp.App.RecordSync.ComposedEndpoint | null {
  const baseText = address.trim();
  const base = parseBaseAddress(address);
  if (base === null) return null;
  const segments = parseDirectory(path);
  if (segments === null) return null;
  const protocol: "http:" | "https:" = base.protocol === "http:" ? "http:" : "https:";
  // 目录为空时保留地址原文，兼容旧版本按完整目录地址保存的本机凭据。
  if (segments.length === 0) return { address: baseText, protocol, encodedDirectory: "" };
  const basePath = base.pathname.replace(/^\/+|\/+$/g, "");
  const encoded = segments.map((segment) => encodeURIComponent(segment));
  // 保留服务端使用的 +、@ 和小写转义，手动编辑的部分仍按普通名称编码。
  const selected = selectedPath.split("/");
  for (let i = 0; i < segments.length; i++) {
    const raw = selected[i];
    if (!raw) break;
    try {
      if (decodeURIComponent(raw) !== segments[i]) break;
    } catch {
      break;
    }
    encoded[i] = raw;
  }
  const encodedDirectory = encoded.join("/");
  base.pathname = `/${basePath ? basePath + "/" : ""}${encodedDirectory}/`;
  const composedAddress = base.toString();
  return composedAddress.length <= 4096
    ? { address: composedAddress, protocol, encodedDirectory }
    : null;
}

/**
 * 仅解析同步命令约定的错误码，避免依赖消息文案或匹配相似前缀。
 * @since Beta v0.14.2
 * @param error - 命令错误
 * @returns 已识别的错误码，其他错误返回 null
 */
export function webdavErrorCode(error: unknown): string | null {
  if (typeof error !== "string") return null;
  return /^((?:WEBDAV|SYNC)_[A-Z0-9_]+)：/.exec(error)?.[1] ?? null;
}

/**
 * 将同步命令错误转换为用户可读的消息。
 * @since Beta v0.14.2
 * @param error - 命令错误
 * @param fallback - 无法解析时的默认消息
 * @returns 用户可读的失败消息
 */
export function describeWebdavFailure(
  error: unknown,
  fallback = "同步失败，请检查 WebDAV 配置、网络和数据后重试。",
): string {
  const code = webdavErrorCode(error);
  if (code === null || typeof error !== "string") return fallback;
  return error.slice(code.length + 1) || fallback;
}

/**
 * 在 URL 规范化前检查原始路径，避免越级段或多重编码改变凭据适用范围。
 * @since Beta v0.14.2
 * @param address - 包含协议和主机名的原始地址
 * @returns 路径是否由安全的独立路径段组成
 */
function validBasePath(address: string): boolean {
  const start = address.indexOf("/", address.indexOf("://") + 3);
  if (start < 0) return true;
  const path = address.slice(start);
  if (path === "/") return true;
  try {
    return path
      .slice(1)
      .replace(/\/$/, "")
      .split("/")
      .every((raw) => validPathSegment(decodeURIComponent(raw)));
  } catch {
    return false;
  }
}
