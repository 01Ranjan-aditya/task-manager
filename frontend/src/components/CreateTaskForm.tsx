import { useState, type FormEvent } from 'react';
import { createTask } from '../api/tasks';
import type { Priority, Task } from '../api/types';
import { Alert } from './Alert';
import { ErrorMessage } from './ErrorMessage';

interface Props {
  onCreated?: (task: Task) => void;
  /** Heading shown above the form. */
  heading?: string;
}

/**
 * Used on both screens. For admins it creates tasks; for staff the API answers 403
 * and the form shows the "permission denied" message instead.
 */
export function CreateTaskForm({ onCreated, heading = 'Create a task' }: Props) {
  const [title, setTitle] = useState('');
  const [description, setDescription] = useState('');
  const [priority, setPriority] = useState<Priority>('medium');
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [created, setCreated] = useState<Task | null>(null);

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    setSubmitting(true);
    setError(null);
    setCreated(null);
    try {
      const task = await createTask({ title, description, priority });
      setCreated(task);
      setTitle('');
      setDescription('');
      onCreated?.(task);
    } catch (err) {
      setError(err);
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <form className="card form" onSubmit={handleSubmit}>
      <h3>{heading}</h3>
      <label>
        Title
        <input value={title} onChange={(e) => setTitle(e.target.value)} required maxLength={200} />
      </label>
      <label>
        Description
        <textarea value={description} onChange={(e) => setDescription(e.target.value)} rows={2} />
      </label>
      <label>
        Priority
        <select value={priority} onChange={(e) => setPriority(e.target.value as Priority)}>
          <option value="high">High</option>
          <option value="medium">Medium</option>
          <option value="low">Low</option>
        </select>
      </label>
      <button type="submit" disabled={submitting || !title.trim()}>
        {submitting ? 'Creating…' : 'Create task'}
      </button>
      {created && <Alert kind="success">Created “{created.title}”.</Alert>}
      {error !== null && <ErrorMessage error={error} />}
    </form>
  );
}
