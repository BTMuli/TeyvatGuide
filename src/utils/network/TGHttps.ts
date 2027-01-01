/**
 * 应用请求客户端封装
 * @since Beta v0.14.4
 */

import useAppStore from "@store/app.js";
import { type ClientOptions, fetch } from "@tauri-apps/plugin-http";
import TGLogger from "@utils/system/TGLogger.js";

/** 直连配置：显式代理存在时 reqwest 不再跟随系统代理，noProxy "*" 使代理永不生效 */
const DIRECT_PROXY: ClientOptions["proxy"] = {
  all: { url: "http://127.0.0.1:1", noProxy: "*" },
};

/**
 * 仅保留 HTTP 地址的主机与路径，日志和错误消息均不包含用户信息、查询参数和片段。
 * @since Beta v0.14.4
 * @param url - 完整请求地址
 * @returns 可用于日志的地址
 */
function getSafeEndpoint(url: string): string {
  try {
    const parsed = new URL(url);
    if (parsed.protocol === "https:" || parsed.protocol === "http:") {
      return `${parsed.host}${parsed.pathname}`;
    }
  } catch {
    // 解析失败时也不回显原始地址。
  }
  return "无效请求地址";
}

/**
 * 构建 URL 查询字符串
 * @since Beta v0.10.0
 * @param params - 查询参数
 * @returns 查询字符串
 */
function buildQueryString(params: Record<string, string | number | boolean>): string {
  const searchParams = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    searchParams.append(key, String(value));
  }
  return searchParams.toString();
}

/**
 * 创建 HTTP 错误对象
 * @since Beta v0.14.4
 * @param message - 错误消息
 * @param options - 错误选项
 * @returns HTTP 错误对象
 */
function createHttpError(
  message: string,
  options: TGApp.App.Response.HttpErrParams = {},
): TGApp.App.Response.HttpErr {
  return { message, ...options };
}

/**
 * 在同一次超时控制下发起请求并读完响应体。错误中不保留可能包含凭据的原始异常和响应正文。
 * @since Beta v0.14.4
 * @param url - 实际请求地址
 * @param options - HTTP 请求选项
 * @param config - 超时与主动取消配置
 * @param read - 读取成功响应的正文
 * @returns 原始响应和已读取的数据
 */
async function fetchAndRead<T>(
  url: string,
  options: RequestInit & ClientOptions,
  config: Pick<TGApp.App.Response.ReqConf, "signal" | "timeout">,
  read: (response: Response) => Promise<T>,
): Promise<{ raw: Response; data: T }> {
  const target = `${options.method ?? "GET"} ${getSafeEndpoint(url)}`;
  if (!useAppStore().useProxy) options.proxy = DIRECT_PROXY;
  const controller = new AbortController();
  const signal = config.signal
    ? AbortSignal.any([config.signal, controller.signal])
    : controller.signal;
  const timer = setTimeout(() => {
    if (signal.aborted) return;
    controller.abort();
    void TGLogger.Warn(`[TGHttps] 请求超时，已取消请求: ${target}`).catch(console.error);
  }, config.timeout ?? 60000);
  const start = performance.now();
  let raw: Response | undefined;
  try {
    signal.throwIfAborted();
    raw = await fetch(url, { ...options, signal });
    signal.throwIfAborted();
    if (!raw.ok) {
      // 消费错误响应同样受超时和主动取消控制。
      await raw.text().catch(() => undefined);
      const statusText = `HTTP ${raw.status}`;
      throw createHttpError(`HTTP Error: ${raw.status}`, {
        status: raw.status,
        statusText,
      });
    }
    const data = await read(raw);
    signal.throwIfAborted();
    return { raw, data };
  } catch (error) {
    if (controller.signal.aborted) throw createHttpError(`请求超时: ${target}`);
    if (signal.aborted) throw createHttpError(`请求已取消: ${target}`);
    if (raw && !raw.ok) throw error;
    if (error instanceof SyntaxError) throw createHttpError(`响应 JSON 解析失败: ${target}`);
    throw createHttpError(`${raw ? "读取响应失败" : "网络请求失败"}: ${target}`);
  } finally {
    clearTimeout(timer);
    console.debug(
      `[TGHttps] ${target} ${raw?.status ?? "-"} ${Math.round(performance.now() - start)}ms`,
    );
  }
}

/**
 * 执行 HTTP 请求
 * @since Beta v0.14.4
 * @param method - 请求方法
 * @param url - 请求地址
 * @param config - 请求配置
 * @param validate - 可选的响应数据结构校验；校验失败时抛出 HTTP 错误
 * @returns 响应对象
 */
async function request<T>(
  method: TGApp.App.Response.ReqMethodEnum,
  url: string,
  config: TGApp.App.Response.ReqConf = {},
  validate?: TGApp.App.Response.RespValidate<T>,
): Promise<TGApp.App.Response.Resp<T>> {
  // 构建完整 URL
  let finalUrl = url;
  if (config.query) {
    const queryString = buildQueryString(config.query);
    if (queryString) {
      finalUrl += `?${queryString}`;
    }
  }

  // 构建请求头
  const isFormData = config.body instanceof FormData;
  if (
    isFormData &&
    config.headers &&
    Object.keys(config.headers).some((key) => key.toLowerCase() === "content-type")
  ) {
    throw new TypeError("FormData 请求不得显式设置 Content-Type");
  }

  const httpHeaders = new Headers();
  if (config.headers) {
    for (const [key, value] of Object.entries(config.headers)) {
      httpHeaders.append(key, value);
    }
  }

  // 构建请求选项
  const fetchOptions: RequestInit & ClientOptions = {
    method,
    headers: httpHeaders,
  };

  // 添加请求体
  if (config.body !== undefined) {
    fetchOptions.body =
      typeof config.body === "string" || config.body instanceof FormData
        ? config.body
        : JSON.stringify(config.body);
  }
  if (config.maxRedirections !== undefined) {
    fetchOptions.maxRedirections = config.maxRedirections;
  }

  const { raw, data } = await fetchAndRead<T>(finalUrl, fetchOptions, config, (response) =>
    response.json(),
  );
  if (validate !== undefined && !validate(data)) {
    throw createHttpError(`响应数据结构校验失败: ${method} ${getSafeEndpoint(finalUrl)}`);
  }
  return {
    data,
    status: raw.status,
    statusText: raw.statusText,
    headers: raw.headers,
    raw,
    config,
  };
}

/**
 * 判断是否为 HTTP 错误
 * @since Beta v0.10.0
 * @param error - 错误对象
 * @returns 是否为 HTTP 错误
 */
function isHttpErr(error: unknown): error is TGApp.App.Response.HttpErr {
  return (
    typeof error === "object" &&
    error !== null &&
    "message" in error &&
    typeof error.message === "string"
  );
}

const TGHttps = {
  /**
   * GET 请求
   * @since Beta v0.10.0
   * @param url - 请求地址
   * @param config - 请求配置
   * @param validate - 可选的响应数据结构校验；校验失败时抛出 HTTP 错误
   * @returns 响应对象
   */
  get: <T>(
    url: string,
    config?: TGApp.App.Response.ReqConfParams,
    validate?: TGApp.App.Response.RespValidate<T>,
  ): Promise<TGApp.App.Response.Resp<T>> => request<T>("GET", url, config, validate),

  /**
   * POST 请求
   * @since Beta v0.10.0
   * @param url - 请求地址
   * @param config - 请求配置
   * @param validate - 可选的响应数据结构校验；校验失败时抛出 HTTP 错误
   * @returns 响应对象
   */
  post: <T>(
    url: string,
    config?: TGApp.App.Response.ReqConfParams,
    validate?: TGApp.App.Response.RespValidate<T>,
  ): Promise<TGApp.App.Response.Resp<T>> => request<T>("POST", url, config, validate),

  /**
   * 用于获取图像 ArrayBuffer
   * @since Beta v0.14.4
   * @param url - 图像地址
   * @param config - 可选的超时和取消配置
   * @returns ArrayBuffer
   */
  async buffer(
    url: string,
    config: Pick<TGApp.App.Response.ReqConf, "signal" | "timeout"> = {},
  ): Promise<ArrayBuffer> {
    const { data } = await fetchAndRead(url, {}, config, (response) => response.arrayBuffer());
    return data;
  },

  /**
   * 通用请求方法
   * @since Beta v0.10.0
   * @param method - 请求方法
   * @param url - 请求地址
   * @param config - 请求配置
   * @param validate - 可选的响应数据结构校验；校验失败时抛出 HTTP 错误
   * @returns 响应对象
   */
  request: <T>(
    method: TGApp.App.Response.ReqMethodEnum,
    url: string,
    config?: TGApp.App.Response.ReqConfParams,
    validate?: TGApp.App.Response.RespValidate<T>,
  ): Promise<TGApp.App.Response.Resp<T>> => request<T>(method, url, config, validate),

  /**
   * 获取 ErrMsg
   * @since Beta v0.10.0
   * @param error - 错误对象
   * @returns 错误信息
   */
  getErrMsg(error: unknown): string {
    let res = String(error);
    if (isHttpErr(error)) {
      res = error.status ? `[${error.status}] ${error.statusText}` : error.message;
    }
    return res;
  },
};

export default TGHttps;
