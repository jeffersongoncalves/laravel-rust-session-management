![Laravel Rust Session Management](banners/laravel-rust-session-management.png)

# Laravel Rust Session Management

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-session-management?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-session-management/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-session-management/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-session-management/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-session-management?style=flat-square)](LICENSE.md)

Manage [Laravel for Rust](https://laravel.com/rust) sessions stored with the `database` driver: list a user's active sessions (device, IP, last activity), revoke one, sign a user out everywhere else, and prune expired sessions (`session:prune`, scheduled daily).

Rust port of [jeffersongoncalves/laravel-session-management](https://github.com/jeffersongoncalves/laravel-session-management).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-session-management = { git = "https://github.com/jeffersongoncalves/laravel-rust-session-management" }
```

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_rust_session_management::SessionManagementServiceProvider);
    })
```

It reads the framework's own session settings: `SESSION_DRIVER=database`, `SESSION_TABLE` (default `sessions`), `SESSION_CONNECTION`, `SESSION_LIFETIME`. The `sessions` table is the one the `database` driver already uses; this crate adds no migration.

## Usage

```rust
use laravel_rust_session_management as sessions;

async fn devices(request: Request, user: Authenticated<User>) -> laravel::Result<Json<Value>> {
    let current = request.session()?.id();
    let list: Vec<_> = sessions::for_user(user.id).await?
        .into_iter()
        .map(|s| json!({
            "id": s.id,
            "ip": s.ip_address,
            "agent": s.user_agent,
            "last_activity": s.last_activity.to_string(),
            "current": s.is_current(&current),
        }))
        .collect();
    Ok(Json(json!(list)))
}

sessions::revoke(&["session-id"]).await?;                  // one or more sessions
sessions::revoke_user(user.id, Some(&current)).await?;     // "log out other devices"
sessions::active(false).await?;                            // every signed-in session (true = with guests)
sessions::prune().await?;                                  // expired ones; also `session:prune`, daily
```

Differences from the PHP package: user ids are `i64`, and the payload viewer (`decodePayload` with masked keys) is left out, since it only backed the Filament admin screen.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
