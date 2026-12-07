// The single place that talks HTTP. Components never call fetch() directly.

export const API_URL = import.meta.env.VITE_API_URL ?? 'http://localhost:8080';

/** Error thrown for any non-2xx response (or when the API can't be reached: status 0). */
export class ApiError extends Error {
  readonly status: number;
  readonly code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
  }
}

let authToken: string | null = null;
let onUnauthorized: (() => void) | null = null;

/** Called by AuthContext whenever the user logs in or out. */
export function setAuthToken(token: string | null): void {
  authToken = token;
}

/** Called when an authenticated request gets 401 (e.g. the JWT expired). */
export function setUnauthorizedHandler(handler: (() => void) | null): void {
  onUnauthorized = handler;
}

interface RequestOptions {
  method?: 'GET' | 'POST' | 'PATCH';
  body?: unknown;
}

export async function request<T>(path: string, options: RequestOptions = {}): Promise<T> {
  const headers: Record<string, string> = { Accept: 'application/json' };
  if (options.body !== undefined) headers['Content-Type'] = 'application/json';
  const sentToken = authToken;
  if (sentToken) headers['Authorization'] = `Bearer ${sentToken}`;

  let response: Response;
  try {
    response = await fetch(`${API_URL}${path}`, {
      method: options.method ?? 'GET',
      headers,
      body: options.body !== undefined ? JSON.stringify(options.body) : undefined,
    });
  } catch {
    throw new ApiError(0, 'network_error', `Cannot reach the API at ${API_URL}. Is the Rust backend running?`);
  }

  const text = await response.text();
  const data: unknown = text ? parseJson(text) : null;

  if (!response.ok) {
    const { code, message } = readError(data);
    if (response.status === 401 && sentToken && onUnauthorized) onUnauthorized();
    throw new ApiError(
      response.status,
      code ?? `http_${response.status}`,
      message ?? (text || response.statusText || 'Request failed'),
    );
  }
  return data as T;
}

function parseJson(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
}

/** The API's error body is `{ "error": "forbidden", "message": "..." }`. */
function readError(data: unknown): { code?: string; message?: string } {
  if (data && typeof data === 'object') {
    const record = data as Record<string, unknown>;
    return {
      code: typeof record.error === 'string' ? record.error : undefined,
      message: typeof record.message === 'string' ? record.message : undefined,
    };
  }
  return {};
}
