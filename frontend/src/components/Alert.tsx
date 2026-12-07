import type { ReactNode } from 'react';

type Kind = 'error' | 'success' | 'info' | 'warning';

const ICONS: Record<Kind, string> = { error: '✖', success: '✔', info: 'ℹ', warning: '⚠' };

export function Alert({ kind, title, children }: { kind: Kind; title?: string; children?: ReactNode }) {
  return (
    <div className={`alert alert-${kind}`} role={kind === 'error' || kind === 'warning' ? 'alert' : 'status'}>
      <span className="alert-icon" aria-hidden>
        {ICONS[kind]}
      </span>
      <div>
        {title && <strong>{title}</strong>}
        {children && <div>{children}</div>}
      </div>
    </div>
  );
}
