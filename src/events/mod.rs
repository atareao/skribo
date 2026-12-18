//! Bus de eventos interno (tokio broadcast).
//! Permite desacoplar side-effects (Mastodon, notificaciones) de los handlers.

pub mod comment;

pub use comment::{Event, EventBus};
