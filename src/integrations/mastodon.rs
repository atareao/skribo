//! Integración con Mastodon (federación de comentarios).
//! Publica comentarios aprobados como estatus en una instancia Mastodon.

use crate::config::settings::SettingsStore;
use crate::db::Database;
use crate::models::comment::Comment;
use anyhow::Result;
use std::time::Duration;
use tracing::{debug, warn};

/// Construye el texto formateado para el estatus de Mastodon a partir de un comentario.
pub fn build_status_text(
    comment: &Comment,
    site_url: &str,
    series_slug: &str,
    episode_slug: &str,
) -> String {
    let url = format!(
        "{}/{}/{}/#comment-{}",
        site_url.trim_end_matches('/'),
        series_slug,
        episode_slug,
        comment.id
    );
    let body = strip_html(&comment.content_html);
    let body = truncate_chars(&body, 400);
    format!(
        "💬 Nuevo comentario de {} en {}:\n\n{}\n\n{}",
        comment.author_name, url, body, url
    )
}

/// Publica un comentario aprobado en Mastodon.
/// - Silencioso si Mastodon no está configurado (sin token/instancia).
/// - Timeout 10s.
/// - Actualiza `mastodon_url` del comentario en BD si el POST tiene éxito.
pub async fn federate_comment_to_mastodon(
    db: &Database,
    settings: &SettingsStore,
    comment_id: i64,
    _episode_id: i64,
) -> Result<()> {
    let cfg = settings.get();
    let mastodon = &cfg.mastodon;
    if !mastodon.enabled
        || mastodon.instance_url.trim().is_empty()
        || mastodon.access_token.trim().is_empty()
    {
        debug!(comment_id, "Mastodon federation skipped: not configured");
        return Ok(());
    }

    // Cargar comentario
    let comment =
        match crate::content::comment_repo::get_by_id(&db.read_pool, &comment_id.to_string()).await
        {
            Ok(c) => c,
            Err(e) => {
                warn!(comment_id, error = %e, "Mastodon federation: comment not found");
                return Ok(());
            }
        };

    // Cargar episodio+serie para construir URL pública
    let episode = match crate::content::episode_repo::get_by_id(
        &db.read_pool,
        &comment.episode_id.to_string(),
    )
    .await
    {
        Ok(e) => e,
        Err(e) => {
            warn!(comment_id, error = %e, "Mastodon federation: episode not found");
            return Ok(());
        }
    };

    // Episodes sin serie (pages) no tienen serie para federation
    let series_id = episode.series_id;
    if series_id.is_none() {
        debug!(
            comment_id,
            "Mastodon federation: episode sin serie (page), skipping"
        );
        return Ok(());
    }

    let series = match crate::content::series_repo::get_by_id(
        &db.read_pool,
        &series_id.unwrap().to_string(),
    )
    .await
    {
        Ok(s) => s,
        Err(e) => {
            warn!(comment_id, error = %e, "Mastodon federation: series not found");
            return Ok(());
        }
    };

    let status_text =
        build_status_text(&comment, &cfg.general.site_url, &series.slug, &episode.slug);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?;

    let base = mastodon.instance_url.trim_end_matches('/');
    let endpoint = format!("{}/api/v1/statuses", base);
    let payload = serde_json::json!({
        "status": status_text,
        "visibility": "public"
    });

    let resp = client
        .post(&endpoint)
        .bearer_auth(&mastodon.access_token)
        .json(&payload)
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        warn!(comment_id, %status, body = %body, "Mastodon post failed");
        return Ok(()); // silencioso, no rompe flujo
    }

    let body: serde_json::Value = resp.json().await.unwrap_or_default();
    let mastodon_url = body
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    if !mastodon_url.is_empty() {
        // Actualizar mastodon_url en BD
        let _ = sqlx::query(
            "UPDATE comments SET mastodon_url = ?, updated_at = datetime('now') WHERE id = ?",
        )
        .bind(&mastodon_url)
        .bind(comment_id)
        .execute(&db.write_pool)
        .await;
        debug!(comment_id, mastodon_url = %mastodon_url, "Comment federated to Mastodon");
    }

    Ok(())
}

fn strip_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max).collect();
    out.push('…');
    out
}
