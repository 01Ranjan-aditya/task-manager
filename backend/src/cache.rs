//! Per-user cache for `GET /tasks/view-my-tasks`.
//!
//! Two backends behind one type:
//! - **Redis** (preferred) when `REDIS_URL` is set and reachable. Shared by every API
//!   process and survives API restarts.
//! - **In-memory** fallback (a `HashMap` behind a lock). Limitations: per process only,
//!   lost on restart, and not shared if you run several API instances — so one instance
//!   could serve stale data after another instance invalidated its own copy.
//!
//! Cache failures never fail a request: a Redis error is logged and treated as a miss.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use redis::aio::ConnectionManager;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Clone)]
pub enum TaskCache {
    Redis(Box<ConnectionManager>),
    Memory(Arc<RwLock<HashMap<String, (Instant, String)>>>),
}

impl TaskCache {
    /// Try Redis; fall back to memory if no URL is configured or Redis is unreachable.
    pub async fn connect(redis_url: Option<&str>) -> Self {
        let Some(url) = redis_url else {
            tracing::warn!("REDIS_URL not set; using in-memory cache (single process only)");
            return Self::memory();
        };

        let attempt = async {
            let client = redis::Client::open(url)?;
            client.get_connection_manager().await
        };
        match tokio::time::timeout(Duration::from_secs(3), attempt).await {
            Ok(Ok(manager)) => {
                tracing::info!("connected to Redis");
                Self::Redis(Box::new(manager))
            }
            Ok(Err(err)) => {
                tracing::warn!(error = %err, "could not connect to Redis; using in-memory cache");
                Self::memory()
            }
            Err(_) => {
                tracing::warn!("timed out connecting to Redis; using in-memory cache");
                Self::memory()
            }
        }
    }

    pub fn memory() -> Self {
        Self::Memory(Arc::new(RwLock::new(HashMap::new())))
    }

    pub fn backend_name(&self) -> &'static str {
        match self {
            Self::Redis(_) => "redis",
            Self::Memory(_) => "memory",
        }
    }

    pub fn my_tasks_key(user_id: Uuid) -> String {
        format!("tasks:view-my-tasks:user:{user_id}")
    }

    pub async fn get(&self, key: &str) -> Option<String> {
        match self {
            Self::Redis(manager) => {
                let mut conn = (**manager).clone();
                let result: redis::RedisResult<Option<String>> =
                    redis::cmd("GET").arg(key).query_async(&mut conn).await;
                result.unwrap_or_else(|err| {
                    tracing::warn!(error = %err, key, "redis GET failed; treating as miss");
                    None
                })
            }
            Self::Memory(store) => {
                {
                    let map = store.read().await;
                    match map.get(key) {
                        Some((expires_at, value)) if *expires_at > Instant::now() => {
                            return Some(value.clone())
                        }
                        Some(_) => {} // expired: fall through and remove it
                        None => return None,
                    }
                }
                store.write().await.remove(key);
                None
            }
        }
    }

    pub async fn set(&self, key: &str, value: String, ttl: Duration) {
        match self {
            Self::Redis(manager) => {
                let mut conn = (**manager).clone();
                let result: redis::RedisResult<()> = redis::cmd("SET")
                    .arg(key)
                    .arg(value)
                    .arg("EX")
                    .arg(ttl.as_secs().max(1))
                    .query_async(&mut conn)
                    .await;
                if let Err(err) = result {
                    tracing::warn!(error = %err, key, "redis SET failed");
                }
            }
            Self::Memory(store) => {
                store
                    .write()
                    .await
                    .insert(key.to_string(), (Instant::now() + ttl, value));
            }
        }
    }

    pub async fn invalidate(&self, key: &str) {
        match self {
            Self::Redis(manager) => {
                let mut conn = (**manager).clone();
                let result: redis::RedisResult<()> =
                    redis::cmd("DEL").arg(key).query_async(&mut conn).await;
                if let Err(err) = result {
                    tracing::warn!(error = %err, key, "redis DEL failed");
                }
            }
            Self::Memory(store) => {
                store.write().await.remove(key);
            }
        }
        tracing::debug!(key, "cache invalidated");
    }

    pub async fn invalidate_user(&self, user_id: Uuid) {
        self.invalidate(&Self::my_tasks_key(user_id)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn memory_cache_set_get_invalidate() {
        let cache = TaskCache::memory();
        let id = Uuid::new_v4();
        let key = TaskCache::my_tasks_key(id);

        assert_eq!(cache.get(&key).await, None);
        cache
            .set(&key, "payload".into(), Duration::from_secs(60))
            .await;
        assert_eq!(cache.get(&key).await.as_deref(), Some("payload"));
        cache.invalidate_user(id).await;
        assert_eq!(cache.get(&key).await, None);
    }

    #[tokio::test]
    async fn memory_cache_entries_expire() {
        let cache = TaskCache::memory();
        cache.set("k", "v".into(), Duration::from_millis(20)).await;
        assert!(cache.get("k").await.is_some());
        tokio::time::sleep(Duration::from_millis(40)).await;
        assert!(cache.get("k").await.is_none());
    }
}
