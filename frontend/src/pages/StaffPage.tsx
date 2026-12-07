import { useCallback, useEffect, useRef, useState } from 'react';
import { updateTaskStatus, viewMyTasks } from '../api/tasks';
import type { MyTasksResponse, TaskStatus } from '../api/types';
import { CreateTaskForm } from '../components/CreateTaskForm';
import { ErrorMessage } from '../components/ErrorMessage';
import { EmptyState, Spinner } from '../components/States';
import { TaskTable } from '../components/TaskTable';

/** Staff: see your assigned tasks (from GET /tasks/view-my-tasks) and update their status. */
export function StaffPage() {
  const [data, setData] = useState<MyTasksResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<unknown>(null);
  const [updateError, setUpdateError] = useState<unknown>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setData(await viewMyTasks());
    } catch (err) {
      setError(err);
    } finally {
      setLoading(false);
    }
  }, []);

  // React StrictMode runs effects twice in development. Without this guard the page would
  // fire two requests on mount and the second one would already be a cache hit.
  const loadedOnce = useRef(false);
  useEffect(() => {
    if (loadedOnce.current) return;
    loadedOnce.current = true;
    void load();
  }, [load]);

  async function changeStatus(taskId: string, status: TaskStatus) {
    setUpdateError(null);
    try {
      await updateTaskStatus(taskId, status);
      await load(); // the update invalidated our cache, so this is a fresh read
    } catch (err) {
      setUpdateError(err);
    }
  }

  return (
    <div className="grid">
      <section className="card">
        <div className="section-head">
          <h3>
            My tasks{' '}
            {data && <span className="muted">({data.summary.total_assigned_tasks} assigned)</span>}
          </h3>
          <div className="row">
            {data && (
              <span
                className={`badge ${data.cache.hit ? 'cache-hit' : 'cache-miss'}`}
                title={`Cache key ${data.cache.key} (${data.cache.backend}, TTL ${data.cache.ttl_seconds}s)`}
              >
                cache.hit = {String(data.cache.hit)} · {data.cache.backend}
              </span>
            )}
            <button className="secondary" onClick={() => void load()} disabled={loading}>
              {loading ? 'Loading…' : 'Refresh'}
            </button>
          </div>
        </div>

        {loading && !data ? (
          <Spinner label="Loading your tasks…" />
        ) : error !== null ? (
          <ErrorMessage error={error} />
        ) : !data || data.tasks.length === 0 ? (
          <EmptyState title="No tasks assigned to you">When an admin assigns you tasks they will show up here.</EmptyState>
        ) : (
          <TaskTable
            tasks={data.tasks}
            renderActions={(task) => (
              <select
                aria-label={`Status of ${task.title}`}
                value={task.status}
                onChange={(e) => void changeStatus(task.id, e.target.value as TaskStatus)}
              >
                <option value="todo">To do</option>
                <option value="in_progress">In progress</option>
                <option value="done">Done</option>
              </select>
            )}
          />
        )}
        {updateError !== null && <ErrorMessage error={updateError} />}
      </section>

      <CreateTaskForm heading="Create a task (admins only)" />
    </div>
  );
}
