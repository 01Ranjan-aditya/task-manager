import { ApiError } from '../api/client';
import { Alert } from './Alert';

/** Turns any thrown value into a readable error alert. 403s get a dedicated message. */
export function ErrorMessage({ error }: { error: unknown }) {
  if (error instanceof ApiError && error.status === 403) {
    return (
      <Alert kind="error" title="Permission denied (403 Forbidden)">
        {error.message}
      </Alert>
    );
  }
  if (error instanceof ApiError) {
    return (
      <Alert kind="error" title={error.status ? `Error ${error.status}` : 'Network error'}>
        {error.message}
      </Alert>
    );
  }
  return (
    <Alert kind="error" title="Something went wrong">
      {error instanceof Error ? error.message : String(error)}
    </Alert>
  );
}
