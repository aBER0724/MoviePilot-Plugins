import { UrlScheme } from "nsh";

export const API_BASE = "/api/v1/plugin/WechatSubscribe/portal";
export const TOKEN_KEY = "emby_portal_token";

function apiUrl(path: string): string {
  const current = UrlScheme.url();
  if (current) {
    try {
      const parsed = new URL(current);
      if (parsed.origin && parsed.origin !== "null") {
        return `${parsed.origin}${API_BASE}${path}`;
      }
    } catch {
      // 地址解析失败时使用测试兜底地址
    }
  }
  return `http://localhost${API_BASE}${path}`;
}

export interface User {
  username: string;
  server: string;
}

export interface LoginResult {
  token: string;
  user: User;
}

export interface Subscription {
  id: number | null;
  name: string;
  year: string;
  type: string;
  season: number | null;
  poster: string | null;
  backdrop: string | null;
  vote: number | null;
  description: string;
  state: string;
  last_update: string;
  date: string;
  total_episode: number | null;
  lack_episode: number | null;
  media_source: string | null;
  media_id: string | null;
}

export interface SubscriptionsPayload {
  items: Subscription[];
  total: number;
  page: number;
  count: number;
}

export interface Candidate {
  title: string;
  year: string;
  type: string;
  media_source: string;
  media_id: string;
  number_of_seasons: number | null;
  poster: string | null;
  backdrop: string | null;
  overview: string;
  vote: number | null;
}

export interface SubscribeResult {
  added: boolean;
  exists: boolean;
  message: string;
}

export interface Library {
  server: string;
  id: string;
  item_id: string;
  name: string;
  type: string;
  item_count: number | null;
  image: string | null;
}

export interface EmbyServer {
  name: string;
  type: string;
  libraries: Library[];
}

export interface EmbyLibrariesPayload {
  servers: EmbyServer[];
}

export interface EmbyCard {
  item_id: string;
  server: string;
  title: string;
  year: string;
  type: string;
  item_type: string;
  image: string | null;
  backdrop?: string | null;
  overview?: string;
  subtitle: string;
  played?: boolean | null;
  percent?: number | null;
  rating?: number | null;
  child_count?: number | null;
  played_percentage?: number | null;
  series_name?: string;
  season_number?: number | null;
  episode_number?: number | null;
}

export interface EmbyItemsPayload {
  items: EmbyCard[];
  total_count: number;
  has_more: boolean;
  next_start_index: number | null;
  server: string;
  library_id: string | null;
}

export interface EmbyListPayload {
  items: EmbyCard[];
  keyword?: string;
}

export class ApiError extends Error {
  status: number;

  constructor(message: string, status: number) {
    super(message);
    this.name = "ApiError";
    this.status = status;
  }
}

type Envelope<T> = {
  success: boolean;
  data: T | null;
  message?: string;
};

async function request<T>(
  path: string,
  options: {
    token?: string;
    method?: "GET" | "POST";
    body?: unknown;
    signal?: AbortSignal;
  } = {},
): Promise<T> {
  const headers: Record<string, string> = { Accept: "application/json" };
  if (options.body !== undefined) {
    headers["Content-Type"] = "application/json";
  }
  if (options.token) {
    headers.Authorization = `Bearer ${options.token}`;
  }
  let response: Response;
  try {
    response = await fetch(apiUrl(path), {
      method: options.method ?? "GET",
      headers,
      body:
        options.body === undefined ? undefined : JSON.stringify(options.body),
      signal: options.signal,
    });
  } catch (error) {
    throw new ApiError(
      error instanceof Error ? `网络连接失败：${error.message}` : "网络连接失败",
      0,
    );
  }
  let envelope: Envelope<T> | null = null;
  try {
    envelope = (await response.json()) as Envelope<T>;
  } catch {
    envelope = null;
  }
  if (!response.ok || !envelope || !envelope.success) {
    const message =
      envelope && typeof envelope.message === "string" && envelope.message
        ? envelope.message
        : `请求失败（HTTP ${response.status}）`;
    throw new ApiError(message, response.status);
  }
  return envelope.data as T;
}

export async function portalLogin(code: string): Promise<LoginResult> {
  return request<LoginResult>("/api/login", {
    method: "POST",
    body: { code },
  });
}

export async function portalLogout(token: string): Promise<void> {
  await request("/api/logout", { method: "POST", token, body: {} });
}

export async function portalMe(
  token: string,
  signal?: AbortSignal,
): Promise<User> {
  return request<User>("/api/me", { token, signal });
}

export async function fetchSubscriptions(
  token: string,
  signal?: AbortSignal,
): Promise<SubscriptionsPayload> {
  return request<SubscriptionsPayload>(
    "/api/subscriptions?page=1&count=100",
    { token, signal },
  );
}

export async function searchMedia(
  token: string,
  keyword: string,
  signal?: AbortSignal,
): Promise<{ items: Candidate[]; keyword: string }> {
  return request<{ items: Candidate[]; keyword: string }>(
    "/api/media/search",
    { token, method: "POST", body: { keyword }, signal },
  );
}

export async function subscribeMedia(
  token: string,
  candidate: Candidate,
  season?: number | null,
): Promise<SubscribeResult> {
  return request<SubscribeResult>("/api/media/subscribe", {
    token,
    method: "POST",
    body: {
      title: candidate.title,
      year: candidate.year,
      type: candidate.type,
      media_source: candidate.media_source,
      media_id: candidate.media_id,
      season: season ?? undefined,
    },
  });
}

export async function fetchEmbyLibraries(
  token: string,
  signal?: AbortSignal,
): Promise<EmbyLibrariesPayload> {
  return request<EmbyLibrariesPayload>("/api/emby/libraries", {
    token,
    signal,
  });
}

export async function fetchEmbyLatest(
  token: string,
  server?: string,
  count = 24,
  signal?: AbortSignal,
): Promise<EmbyListPayload> {
  const params = [`count=${count}`];
  if (server) {
    params.push(`server=${encodeURIComponent(server)}`);
  }
  return request<EmbyListPayload>(
    `/api/emby/latest?${params.join("&")}`,
    { token, signal },
  );
}

export async function fetchEmbyItems(
  token: string,
  server: string,
  libraryId: string,
  start = 0,
  limit = 30,
  signal?: AbortSignal,
): Promise<EmbyItemsPayload> {
  const params = [
    `server=${encodeURIComponent(server)}`,
    `library_id=${encodeURIComponent(libraryId)}`,
    `start=${start}`,
    `limit=${limit}`,
  ];
  return request<EmbyItemsPayload>(
    `/api/emby/items?${params.join("&")}`,
    { token, signal },
  );
}

export async function searchEmby(
  token: string,
  keyword: string,
  server?: string,
  signal?: AbortSignal,
): Promise<EmbyListPayload> {
  const params = [`keyword=${encodeURIComponent(keyword)}`];
  if (server) {
    params.push(`server=${encodeURIComponent(server)}`);
  }
  return request<EmbyListPayload>(
    `/api/emby/search?${params.join("&")}`,
    { token, signal },
  );
}
