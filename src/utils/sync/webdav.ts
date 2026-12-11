/**
 * WebDAV 同步地址与输入校验工具。
 * @since Beta v0.14.2
 */

/**
 * 校验 WebDAV 地址，拒绝账号、查询、片段和非 HTTP(S) 协议。
 * @since Beta v0.14.2
 * @param value - 原始输入
 * @returns 解析后的地址；无效时返回 null
 */
export function parseBaseAddress(value: string): URL | null {
  const text = value.trim();
  if (text === "" || text.length > 4096 || text.includes("?") || text.includes("#")) return null;
  try {
    const url = new URL(text);
    if (
      (url.protocol !== "http:" && url.protocol !== "https:") ||
      url.hostname === "" ||
      url.username !== "" ||
      url.password !== "" ||
      url.search !== "" ||
      url.hash !== ""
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
  if (text === "") return [];
  if (
    text.length > 2048 ||
    text.includes("\\") ||
    text.includes("?") ||
    text.includes("#") ||
    hasControlChars(text)
  ) {
    return null;
  }
  const trimmed = text.replace(/^\/+|\/+$/g, "");
  if (trimmed === "") return [];
  const segments = trimmed.split("/");
  return segments.some((segment) => segment === "" || segment === "." || segment === "..")
    ? null
    : segments;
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
    value.length > 0 && value.length <= 1024 && !value.includes(":") && !hasControlChars(value)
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
  const rootSegments = credentialScopeSegments(root);
  const targetSegments = credentialScopeSegments(target);
  return (
    rootSegments !== null &&
    targetSegments !== null &&
    rootSegments.length <= targetSegments.length &&
    rootSegments.every((segment, index) => segment === targetSegments[index])
  );
}

/**
 * 把 WebDAV 地址与目录合成为后端使用的完整目录 URL。
 * @since Beta v0.14.2
 * @param address - WebDAV 基础地址
 * @param path - 相对目录，默认使用地址根目录
 * @returns 合法目标；地址或目录无效时返回 null
 */
export function composeWebdavEndpoint(
  address: string,
  path: string,
): { address: string; protocol: "http:" | "https:" } | null {
  const baseText = address.trim();
  const base = parseBaseAddress(baseText);
  if (base === null) return null;
  const segments = parseDirectory(path);
  if (segments === null) return null;
  const protocol: "http:" | "https:" = base.protocol === "http:" ? "http:" : "https:";
  // 目录为空时保留地址原文，兼容旧版本按完整目录地址保存的本机凭据。
  if (segments.length === 0) return { address: baseText, protocol };
  const basePath = base.pathname.replace(/^\/+|\/+$/g, "");
  const encoded = segments.map((segment) => encodeURIComponent(segment));
  base.pathname = `/${[basePath, ...encoded].filter((part) => part !== "").join("/")}/`;
  const composedAddress = base.toString();
  return composedAddress.length <= 4096 ? { address: composedAddress, protocol } : null;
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
  if (typeof error === "string" && (error.startsWith("WEBDAV_") || error.startsWith("SYNC_"))) {
    const separator = error.indexOf("：");
    return separator >= 0 ? error.slice(separator + 1) : fallback;
  }
  return fallback;
}

/**
 * 解析凭据地址的安全路径段。
 * @since Beta v0.14.2
 * @param address - 待解析的 WebDAV 地址
 * @returns 安全路径段；地址包含歧义路径时返回 null
 */
function credentialScopeSegments(address: string): Array<string> | null {
  if (address.includes("\\")) return null;
  const rest = address.slice(address.indexOf("://") + 3);
  const index = rest.indexOf("/");
  const path = index < 0 ? "/" : rest.slice(index);
  if (path.includes("//")) return null;
  const stripped = path.replace(/^\/|\/$/g, "");
  if (stripped === "") return [];
  try {
    const segments = stripped.split("/").map((segment) => decodeURIComponent(segment));
    return segments.some(
      (segment) =>
        segment === "" ||
        segment === "." ||
        segment === ".." ||
        /[/\\;]/.test(segment) ||
        /%[0-9a-f]{2}/i.test(segment) ||
        hasControlChars(segment),
    )
      ? null
      : new URL(address).pathname.replace(/^\/|\/$/g, "").split("/");
  } catch {
    return null;
  }
}
