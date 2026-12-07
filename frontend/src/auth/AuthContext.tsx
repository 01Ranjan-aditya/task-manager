import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { setAuthToken, setUnauthorizedHandler } from '../api/client';
import type { TokenResponse, User } from '../api/types';

interface Session {
  token: string;
  user: User;
  expiresAt: number; // epoch ms
}

interface AuthContextValue {
  user: User | null;
  signIn: (response: TokenResponse) => void;
  signOut: (reason?: string) => void;
  /** Why the user was signed out (e.g. token expired), shown on the login screen. */
  signOutReason: string | null;
}

// sessionStorage: survives a page refresh, cleared when the tab closes.
// (Trade-off: readable by JS on this origin. An httpOnly cookie would be safer in production.)
const STORAGE_KEY = 'task-manager.session';

function loadSession(): Session | null {
  try {
    const raw = sessionStorage.getItem(STORAGE_KEY);
    if (!raw) return null;
    const session = JSON.parse(raw) as Session;
    if (session.expiresAt <= Date.now()) {
      sessionStorage.removeItem(STORAGE_KEY);
      return null;
    }
    return session;
  } catch {
    return null;
  }
}

const AuthContext = createContext<AuthContextValue | null>(null);

export function AuthProvider({ children }: { children: ReactNode }) {
  const [session, setSession] = useState<Session | null>(() => {
    const restored = loadSession();
    // Set synchronously so the very first API call after a refresh is authenticated.
    setAuthToken(restored?.token ?? null);
    return restored;
  });
  const [signOutReason, setSignOutReason] = useState<string | null>(null);

  const signIn = useCallback((response: TokenResponse) => {
    const next: Session = {
      token: response.access_token,
      user: response.user,
      expiresAt: Date.now() + response.expires_in * 1000,
    };
    setAuthToken(next.token);
    sessionStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    setSignOutReason(null);
    setSession(next);
  }, []);

  const signOut = useCallback((reason?: string) => {
    setAuthToken(null);
    sessionStorage.removeItem(STORAGE_KEY);
    setSignOutReason(reason ?? null);
    setSession(null);
  }, []);

  // If any authenticated request comes back 401, the token is no longer valid.
  useEffect(() => {
    setUnauthorizedHandler(() => signOut('Your session has expired. Please log in again.'));
    return () => setUnauthorizedHandler(null);
  }, [signOut]);

  const value = useMemo<AuthContextValue>(
    () => ({ user: session?.user ?? null, signIn, signOut, signOutReason }),
    [session, signIn, signOut, signOutReason],
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) throw new Error('useAuth must be used inside <AuthProvider>');
  return ctx;
}
