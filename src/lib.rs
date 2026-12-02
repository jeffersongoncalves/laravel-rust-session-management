//! Manage the `database` session driver's sessions in Laravel for Rust: list a user's active
//! sessions (device, IP, last activity), revoke one, revoke all of a user's other sessions, and
//! prune expired ones (`session:prune`, scheduled daily).

use std::time::Duration;

use laravel::config::{Config, Env};
use laravel::console::clap;
use laravel::container::Registrar;
use laravel::db::{self, AnyConnection, Builder, col};
use laravel::foundation::ServiceProvider;
use laravel::time::Timestamp;

/// A stored session, without its payload.
#[derive(Debug, Clone, PartialEq, Eq, db::FromRow)]
pub struct Session {
    pub id: String,
    pub user_id: Option<i64>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub last_activity: Timestamp,
}

impl Session {
    /// Whether the session idled out (`SESSION_LIFETIME`).
    #[must_use]
    pub fn is_expired(&self) -> bool {
        self.last_activity < expires_before()
    }

    /// Whether this is the session of the request being handled (pass `request.session()?.id()`).
    #[must_use]
    pub fn is_current(&self, current_id: &str) -> bool {
        self.id == current_id
    }
}

fn connection() -> laravel::Result<AnyConnection> {
    let config = laravel::config::config();
    match &config.session.connection {
        Some(name) => db::connection(name),
        None => db::default_connection(),
    }
}

fn sessions() -> laravel::Result<Builder> {
    let table = laravel::config::config().session.table.clone();
    Ok(connection()?.table(table.as_str()))
}

/// Sessions idle since before this instant have expired.
#[must_use]
pub fn expires_before() -> Timestamp {
    let lifetime: Duration = *laravel::config::config().session.lifetime;
    Timestamp::now()
        .checked_sub(lifetime)
        .unwrap_or(Timestamp::MIN)
}

const COLUMNS: [&str; 5] = ["id", "user_id", "ip_address", "user_agent", "last_activity"];

/// `user_id`'s active sessions, most recent first.
///
/// # Errors
///
/// When the query fails (for instance without the `sessions` table).
pub async fn for_user(user_id: i64) -> laravel::Result<Vec<Session>> {
    sessions()?
        .select(COLUMNS)
        .filter(col("user_id").eq(user_id) & col("last_activity").ge(expires_before()))
        .order_by(col("last_activity").desc())
        .get()
        .await
}

/// Active sessions of every user (and guests when `include_guests`), most recent first.
///
/// # Errors
///
/// When the query fails.
pub async fn active(include_guests: bool) -> laravel::Result<Vec<Session>> {
    let mut query = sessions()?
        .select(COLUMNS)
        .filter(col("last_activity").ge(expires_before()));
    if !include_guests {
        query = query.filter(col("user_id").is_not_null());
    }
    query.order_by(col("last_activity").desc()).get().await
}

/// Delete the given sessions. Returns how many were deleted.
///
/// # Errors
///
/// When the delete fails.
pub async fn revoke(ids: &[&str]) -> laravel::Result<u64> {
    if ids.is_empty() {
        return Ok(0);
    }
    sessions()?
        .filter(col("id").is_in(ids.to_vec()))
        .delete()
        .await
}

/// Delete every session of `user_id`, except `except` (usually the current one).
///
/// # Errors
///
/// When the delete fails.
pub async fn revoke_user(user_id: i64, except: Option<&str>) -> laravel::Result<u64> {
    let mut query = sessions()?.filter(col("user_id").eq(user_id));
    if let Some(except) = except {
        query = query.filter(col("id").ne(except));
    }
    query.delete().await
}

/// Delete expired sessions. Returns how many were deleted.
///
/// # Errors
///
/// When the delete fails.
pub async fn prune() -> laravel::Result<u64> {
    sessions()?
        .filter(col("last_activity").lt(expires_before()))
        .delete()
        .await
}

/// `session:prune`.
#[derive(clap::Parser)]
#[command(name = "session:prune", about = "Delete expired database sessions")]
pub struct PruneSessionsCommand;

#[laravel::console::command]
impl PruneSessionsCommand {
    async fn handle(self) -> laravel::Result<()> {
        let count = prune().await?;
        println!("{count} expired session(s) pruned.");
        Ok(())
    }
}

/// Registers `session:prune` and schedules it daily.
pub struct SessionManagementServiceProvider;

impl ServiceProvider for SessionManagementServiceProvider {
    fn config(&self, _config: &mut Config, _env: &Env) {}

    fn register(&self, app: &mut Registrar) {
        app.commands().add::<PruneSessionsCommand>();
        app.schedule()
            .call(async || {
                prune().await?;
                Ok(())
            })
            .name("session:prune")
            .daily();
    }
}
