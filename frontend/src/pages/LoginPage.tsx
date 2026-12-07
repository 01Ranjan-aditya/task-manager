import { useState, type FormEvent } from 'react';
import { fetchLatestDevEmail, login, verifyTwoFactor } from '../api/auth';
import type { LoginResponse } from '../api/types';
import { Alert } from '../components/Alert';
import { ErrorMessage } from '../components/ErrorMessage';
import { useAuth } from '../auth/AuthContext';

const DEMO_ACCOUNTS = [
  { label: 'Admin', email: 'admin@example.com', password: 'Admin@123' },
  { label: 'James Bond', email: 'jamesbond@example.com', password: 'Bond@007' },
];

/** Two steps: email + password → 6-digit code → JWT. */
export function LoginPage() {
  const [challenge, setChallenge] = useState<{ email: string; response: LoginResponse } | null>(null);

  return (
    <div className="login-page">
      {challenge ? (
        <TwoFactorStep email={challenge.email} challenge={challenge.response} onBack={() => setChallenge(null)} />
      ) : (
        <CredentialsStep onChallenge={(email, response) => setChallenge({ email, response })} />
      )}
    </div>
  );
}

function CredentialsStep({ onChallenge }: { onChallenge: (email: string, r: LoginResponse) => void }) {
  const { signOutReason } = useAuth();
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<unknown>(null);

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    setSubmitting(true);
    setError(null);
    try {
      const response = await login(email, password);
      onChallenge(email.trim().toLowerCase(), response);
    } catch (err) {
      setError(err);
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <form className="card form" onSubmit={handleSubmit}>
      <h2>Sign in</h2>
      <p className="muted">Step 1 of 2 — email and password</p>
      {signOutReason && <Alert kind="warning">{signOutReason}</Alert>}
      <label>
        Email
        <input type="email" value={email} onChange={(e) => setEmail(e.target.value)} autoComplete="username" required />
      </label>
      <label>
        Password
        <input
          type="password"
          value={password}
          onChange={(e) => setPassword(e.target.value)}
          autoComplete="current-password"
          required
        />
      </label>
      <button type="submit" disabled={submitting}>
        {submitting ? 'Checking…' : 'Continue'}
      </button>
      {error !== null && <ErrorMessage error={error} />}

      {import.meta.env.DEV && (
        <div className="dev-box">
          <span className="muted small">Dev: fill a seeded account (run POST /seed/users first)</span>
          <div className="row">
            {DEMO_ACCOUNTS.map((account) => (
              <button
                key={account.email}
                type="button"
                className="secondary"
                onClick={() => {
                  setEmail(account.email);
                  setPassword(account.password);
                }}
              >
                {account.label}
              </button>
            ))}
          </div>
        </div>
      )}
    </form>
  );
}

function TwoFactorStep({
  email,
  challenge,
  onBack,
}: {
  email: string;
  challenge: LoginResponse;
  onBack: () => void;
}) {
  const { signIn } = useAuth();
  const [code, setCode] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [devHint, setDevHint] = useState<string | null>(null);

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    setSubmitting(true);
    setError(null);
    try {
      signIn(await verifyTwoFactor(challenge.login_challenge_id, code.trim()));
    } catch (err) {
      setError(err);
      setSubmitting(false);
    }
  }

  async function fillFromDevLog() {
    setError(null);
    try {
      const mail = await fetchLatestDevEmail(email);
      setCode(mail.code);
      setDevHint(`Code ${mail.code} read from the dev email log (sent to ${mail.to}).`);
    } catch (err) {
      setError(err);
    }
  }

  return (
    <form className="card form" onSubmit={handleSubmit}>
      <h2>Verify it's you</h2>
      <p className="muted">Step 2 of 2 — {challenge.message}</p>
      <label>
        6-digit code
        <input
          className="code-input"
          value={code}
          onChange={(e) => setCode(e.target.value.replace(/\D/g, '').slice(0, 6))}
          inputMode="numeric"
          autoComplete="one-time-code"
          placeholder="123456"
          required
          autoFocus
        />
      </label>
      <button type="submit" disabled={submitting || code.length !== 6}>
        {submitting ? 'Verifying…' : 'Verify and sign in'}
      </button>
      <button type="button" className="link" onClick={onBack}>
        ← Use a different account
      </button>
      {devHint && <Alert kind="info">{devHint}</Alert>}
      {error !== null && <ErrorMessage error={error} />}

      {import.meta.env.DEV && (
        <div className="dev-box">
          <span className="muted small">
            Dev: the code is printed in the API console, or read it from GET /dev/email-logs/latest
          </span>
          <button type="button" className="secondary" onClick={fillFromDevLog}>
            Fetch code from dev email log
          </button>
        </div>
      )}
    </form>
  );
}
