import { useCallback, useEffect, useState } from 'react';
import { assignTasks, listAllTasks, listUsers } from '../api/tasks';
import type { Task, User } from '../api/types';
import { Alert } from '../components/Alert';
import { CreateTaskForm } from '../components/CreateTaskForm';
import { ErrorMessage } from '../components/ErrorMessage';
import { EmptyState, Spinner } from '../components/States';
import { TaskTable } from '../components/TaskTable';

/** Admin: create tasks, then select tasks and assign them to a staff member. */
export function AdminPage() {
  const [tasks, setTasks] = useState<Task[]>([]);
  const [staff, setStaff] = useState<User[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<unknown>(null);

  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [assignee, setAssignee] = useState('');
  const [assigning, setAssigning] = useState(false);
  const [assignError, setAssignError] = useState<unknown>(null);
  const [assignSuccess, setAssignSuccess] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const [taskList, userList] = await Promise.all([listAllTasks(), listUsers()]);
      setTasks(taskList.tasks);
      const staffUsers = userList.users.filter((u) => u.role === 'staff');
      setStaff(staffUsers);
      setAssignee((current) => current || staffUsers[0]?.email || '');
    } catch (err) {
      setLoadError(err);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  function toggle(taskId: string) {
    setAssignSuccess(null);
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(taskId)) next.delete(taskId);
      else next.add(taskId);
      return next;
    });
  }

  async function handleAssign() {
    setAssigning(true);
    setAssignError(null);
    setAssignSuccess(null);
    try {
      const result = await assignTasks([...selected], assignee);
      setAssignSuccess(`Assigned ${result.count} task(s) to ${result.assigned_to}.`);
      setSelected(new Set());
      await load();
    } catch (err) {
      setAssignError(err);
    } finally {
      setAssigning(false);
    }
  }

  const assigneeName = staff.find((u) => u.email === assignee)?.full_name ?? assignee;

  return (
    <div className="grid">
      <CreateTaskForm onCreated={() => void load()} />

      <section className="card">
        <div className="section-head">
          <h3>All tasks {!loading && <span className="muted">({tasks.length})</span>}</h3>
          <button className="secondary" onClick={() => void load()} disabled={loading}>
            Refresh
          </button>
        </div>

        {loading && tasks.length === 0 ? (
          <Spinner label="Loading tasks…" />
        ) : loadError !== null ? (
          <ErrorMessage error={loadError} />
        ) : tasks.length === 0 ? (
          <EmptyState title="No tasks yet">Create your first task with the form.</EmptyState>
        ) : (
          <>
            <TaskTable tasks={tasks} selectedIds={selected} onToggle={toggle} />
            <div className="assign-bar">
              <span>{selected.size} selected</span>
              <label className="inline">
                Assign to
                <select value={assignee} onChange={(e) => setAssignee(e.target.value)}>
                  {staff.length === 0 && <option value="">No staff users</option>}
                  {staff.map((u) => (
                    <option key={u.id} value={u.email}>
                      {u.full_name} ({u.email})
                    </option>
                  ))}
                </select>
              </label>
              <button onClick={handleAssign} disabled={assigning || selected.size === 0 || !assignee}>
                {assigning ? 'Assigning…' : `Assign ${selected.size || ''} to ${assigneeName || '…'}`}
              </button>
            </div>
          </>
        )}
        {assignSuccess && <Alert kind="success">{assignSuccess}</Alert>}
        {assignError !== null && <ErrorMessage error={assignError} />}
      </section>
    </div>
  );
}
