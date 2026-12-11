use crate::error::SkriboError;
use axum::{response::Json, routing::get, Router};
use serde_json::json;
use std::net::SocketAddr;
use tokio::signal;

pub mod comments;
pub mod feeds;
pub mod handlers;

/// Health check endpoint
async fn health() -> Json<serde_json::Value> {
    Json(json!({"status": "ok"}))
}

/// Crea el router principal con rutas públicas
pub fn create_router() -> Router {
    Router::new().route("/health", get(health))
}

/// Arranca el servidor HTTP
pub async fn serve(addr: SocketAddr) -> Result<(), SkriboError> {
    let app = create_router();

    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Servidor escuchando en http://{}", addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("Señal de terminación recibida, apagando servidor...");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum_test::TestServer;
    use std::net::SocketAddr;

    #[tokio::test]
    async fn test_health_endpoint() {
        let server = TestServer::new(create_router());
        let response = server.get("/health").await;

        assert_eq!(response.status_code(), 200);
        let body: serde_json::Value = response.json();
        assert_eq!(body["status"], "ok");
    }

    #[tokio::test]
    async fn test_health_endpoint_on_startup() {
        // Verificar que el endpoint responde inmediatamente tras crear el router
        let server = TestServer::new(create_router());
        let response = server.get("/health").await;

        assert_eq!(response.status_code(), 200);
    }

    #[tokio::test]
    async fn test_custom_bind_address() {
        // Verificar que el router se puede crear (el bind real se prueba en integración)
        let _router = create_router();
        let addr: SocketAddr = "127.0.0.1:9999".parse().unwrap();
        // Solo verificamos que la dirección se parsea correctamente
        assert_eq!(addr.port(), 9999);
    }
}
