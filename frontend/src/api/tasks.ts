import { request } from './client';
import type {
  AssignTasksResponse,
  CreateTaskInput,
  MyTasksResponse,
  Task,
  TaskListResponse,
  TaskStatus,
  UsersResponse,
} from './types';

export function createTask(input: CreateTaskInput): Promise<Task> {
  return request<Task>('/tasks', { method: 'POST', body: input });
}

export function listAllTasks(): Promise<TaskListResponse> {
  return request<TaskListResponse>('/tasks');
}

export function assignTasks(taskIds: string[], assigneeEmail: string): Promise<AssignTasksResponse> {
  return request<AssignTasksResponse>('/tasks/assign', {
    method: 'POST',
    body: { task_ids: taskIds, assignee_email: assigneeEmail },
  });
}

export function viewMyTasks(): Promise<MyTasksResponse> {
  return request<MyTasksResponse>('/tasks/view-my-tasks');
}

export function updateTaskStatus(taskId: string, status: TaskStatus): Promise<Task> {
  return request<Task>(`/tasks/${taskId}`, { method: 'PATCH', body: { status } });
}

export function listUsers(): Promise<UsersResponse> {
  return request<UsersResponse>('/users');
}
