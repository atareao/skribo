use crate::models::comment::CommentStatus;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

/// Eventos de dominio emitidos por handlers/repos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(clippy::enum_variant_names)]
pub enum Event {
    CommentCreated {
        comment_id: i64,
        episode_id: i64,
        author_name: String,
        status: CommentStatus,
    },
    CommentApproved {
        comment_id: i64,
        episode_id: i64,
    },
    CommentSpammed {
        comment_id: i64,
        episode_id: i64,
    },
}

/// Bus de eventos usando tokio::sync::broadcast.
/// Clonable: el Sender se comparte entre handlers.
#[derive(Clone, Debug)]
pub struct EventBus {
    tx: broadcast::Sender<Event>,
}

impl EventBus {
    pub fn new() -> Self {
        let (tx, _rx) = broadcast::channel(64);
        Self { tx }
    }

    /// Publica un evento. Ignora error si no hay suscriptores.
    #[allow(dead_code)]
    pub fn publish(&self, event: Event) {
        let _ = self.tx.send(event);
    }

    /// Crea un receptor para suscriptores.
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.tx.subscribe()
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}
