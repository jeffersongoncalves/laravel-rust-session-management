use std::time::Duration;

use laravel::config::Env;
use laravel::db::{self, values};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel_rust_session_management::{
    SessionManagementServiceProvider, active, for_user, prune, revoke, revoke_user,
};

fn app() -> Application {
    Application::configure()
        .replace_env(Env::from_iter([
            ("APP_ENV", "testing"),
            ("DB_CONNECTION", "primary"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("SESSION_LIFETIME", "120"),
        ]))
        .with_providers(|providers| {
            providers.add(SessionManagementServiceProvider);
        })
        .refresh_database()
        .create()
}

async fn seed() -> laravel::Result<()> {
    db::default_connection()?
        .schema()
        .create("sessions", |table| {
            table.string("id").primary();
            table.big_integer("user_id").nullable().index();
            table.string("ip_address").nullable();
            table.text("user_agent").nullable();
            table.text("payload");
            table.timestamp("last_activity").index();
        })
        .await?;
    let now = Timestamp::now();
    let old = now - Duration::from_secs(3 * 60 * 60);
    for (id, user, at) in [
        ("a", Some(1_i64), now),
        ("b", Some(1), now - Duration::from_secs(60)),
        ("c", Some(2), now),
        ("d", None, now),
        ("e", Some(1), old),
    ] {
        db::table("sessions")
            .insert(values! {
                id: id,
                user_id: user,
                ip_address: Some("127.0.0.1"),
                user_agent: Some("Firefox"),
                payload: "",
                last_activity: at,
            })
            .await?;
    }
    Ok(())
}

#[tokio::test]
async fn lists_revokes_and_prunes() {
    app()
        .scope(async || {
            seed().await?;

            let mine = for_user(1).await?;
            let ids: Vec<&str> = mine.iter().map(|s| s.id.as_str()).collect();
            assert_eq!(ids, ["a", "b"], "active only, most recent first");
            assert!(mine[0].is_current("a") && !mine[0].is_expired());
            assert_eq!(mine[0].user_agent.as_deref(), Some("Firefox"));

            assert_eq!(active(false).await?.len(), 3);
            assert_eq!(active(true).await?.len(), 4, "with the guest");

            assert_eq!(revoke_user(1, Some("a")).await?, 2, "b and the expired e");
            assert_eq!(for_user(1).await?.len(), 1);
            assert_eq!(revoke(&["c"]).await?, 1);
            assert_eq!(revoke(&[]).await?, 0);
            assert_eq!(prune().await?, 0, "nothing expired left");
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
