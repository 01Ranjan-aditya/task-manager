import { request } from './client';
import type { DevEmail, LoginResponse, TokenResponse } from './types';

export function login(email: string, password: string): Promise<LoginResponse> {
  return request<LoginResponse>('/auth/login', { method: 'POST', body: { email, password } });
}

export function verifyTwoFactor(loginChallengeId: string, code: string): Promise<TokenResponse> {
  return request<TokenResponse>('/auth/verify-2fa', {
    method: 'POST',
    body: { login_challenge_id: loginChallengeId, code },
  });
}

/** Development only: read the latest "sent" email from the API's dev outbox. */
export function fetchLatestDevEmail(email: string): Promise<DevEmail> {
  return request<DevEmail>(`/dev/email-logs/latest?email=${encodeURIComponent(email)}`);
}
