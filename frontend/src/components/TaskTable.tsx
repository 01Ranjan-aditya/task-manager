import type { ReactNode } from 'react';
import type { Task } from '../api/types';

interface Props {
  tasks: Task[];
  /** When provided, a checkbox column is shown. */
  selectedIds?: Set<string>;
  onToggle?: (taskId: string) => void;
  /** Optional extra cell per row (e.g. a status dropdown). */
  renderActions?: (task: Task) => ReactNode;
}

const STATUS_LABEL: Record<Task['status'], string> = {
  todo: 'To do',
  in_progress: 'In progress',
  done: 'Done',
};

export function TaskTable({ tasks, selectedIds, onToggle, renderActions }: Props) {
  const selection = selectedIds && onToggle ? { ids: selectedIds, toggle: onToggle } : null;

  return (
    <div className="table-wrap">
      <table>
        <thead>
          <tr>
            {selection && <th aria-label="Select" />}
            <th>Title</th>
            <th>Priority</th>
            <th>Status</th>
            <th>Assigned to</th>
            {renderActions && <th>Actions</th>}
          </tr>
        </thead>
        <tbody>
          {tasks.map((task) => (
            <tr key={task.id} className={selection?.ids.has(task.id) ? 'selected' : undefined}>
              {selection && (
                <td>
                  <input
                    type="checkbox"
                    aria-label={`Select ${task.title}`}
                    checked={selection.ids.has(task.id)}
                    onChange={() => selection.toggle(task.id)}
                  />
                </td>
              )}
              <td>
                <div className="task-title">{task.title}</div>
                {task.description && <div className="muted small">{task.description}</div>}
              </td>
              <td>
                <span className={`badge priority-${task.priority}`}>{task.priority}</span>
              </td>
              <td>
                <span className={`badge status-${task.status}`}>{STATUS_LABEL[task.status]}</span>
              </td>
              <td>{task.assigned_to ?? <span className="muted">Unassigned</span>}</td>
              {renderActions && <td>{renderActions(task)}</td>}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
