// Shapes returned by the Rust API. Keep in sync with backend/src/routes/*.rs.

export type Role = 'admin' | 'staff';
export type TaskStatus = 'todo' | 'in_progress' | 'done';
export type Priority = 'low' | 'medium' | 'high';

export interface User {
  id: string;
  full_name: string;
  email: string;
  role: Role;
}

export interface Task {
  id: string;
  title: string;
  description: string;
  status: TaskStatus;
  priority: Priority;
  assigned_to: string | null;
  created_by: string;
  created_at: string;
  updated_at: string;
}

export interface LoginResponse {
  login_challenge_id: string;
  expires_at: string;
  message: string;
}

export interface TokenResponse {
  access_token: string;
  token_type: 'Bearer';
  expires_in: number;
  user: User;
}

export interface CacheMeta {
  hit: boolean;
  backend: 'redis' | 'memory';
  key: string;
  ttl_seconds: number;
}

export interface MyTasksResponse {
  user: { email: string; role: Role };
  tasks: Task[];
  summary: { total_assigned_tasks: number };
  cache: CacheMeta;
}

export interface TaskListResponse {
  tasks: Task[];
  total: number;
}

export interface AssignTasksResponse {
  assigned_to: string;
  count: number;
  tasks: Task[];
}

export interface UsersResponse {
  users: User[];
}

export interface CreateTaskInput {
  title: string;
  description?: string;
  priority: Priority;
}

export interface DevEmail {
  to: string;
  subject: string;
  body: string;
  code: string;
  login_challenge_id: string;
  sent_at: string;
  expires_at: string;
}
