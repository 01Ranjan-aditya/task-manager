import { useAuth } from '../auth/AuthContext';

export function Header() {
  const { user, signOut } = useAuth();
  return (
    <header className="header">
      <h1>Task Manager</h1>
      {user && (
        <div className="header-user">
          <span>
            {user.full_name} <span className="muted">({user.email})</span>
          </span>
          <span className={`badge role-${user.role}`}>{user.role}</span>
          <button className="secondary" onClick={() => signOut()}>
            Log out
          </button>
        </div>
      )}
    </header>
  );
}
