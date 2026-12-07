import { useAuth } from './auth/AuthContext';
import { Header } from './components/Header';
import { AdminPage } from './pages/AdminPage';
import { LoginPage } from './pages/LoginPage';
import { StaffPage } from './pages/StaffPage';

/** Screen selection by auth state and role. The API still enforces every permission. */
export function App() {
  const { user } = useAuth();

  return (
    <>
      <Header />
      <main className="container">
        {!user ? <LoginPage /> : user.role === 'admin' ? <AdminPage /> : <StaffPage />}
      </main>
    </>
  );
}
