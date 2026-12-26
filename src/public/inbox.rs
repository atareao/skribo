//! Inbox ActivityPub mínimo (Mastodon → Skribo).
//!
//! Slice T5.5: recibe actividades `Create/Note` y crea comentarios federados
//! aprobados cuando el `inReplyTo` apunta a un episodio publicado (o a la
//! intro de una serie con `allow_comments_on_intro=true`).
//!
//! ## Seguridad / deuda conocida
//!
//! **Sin verificación de firma HTTP en este slice.** Una actividad entrante
//! sin cabecera `Signature` (o con firma no verificada) se acepta igualmente
//! siempre que el payload sea válido y el `inReplyTo` resuelva a un recurso
//! local. Esto es deuda explícita: antes de exponer el inbox en producción
//! debe añadirse verificación de firma HTTP (HTTP Signatures / Linked Data
//! Signatures) y validación del actor. Mientras tanto se registra un `warn`
//! cuando llega una actividad sin cabecera `Signature`.

use std::sync::Arc;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use tracing::warn;

use crate::content::comment_repo;
use crate::models::comment::ActivityPubNote;
use crate::models::episode::EpisodeStatus;
use crate::models::series::SeriesStatus;
use crate::web::AppState;

#[derive(Debug, Deserialize)]
pub struct InboxActivity {
    #[serde(rename = "type", default)]
    pub activity_type: Option<String>,
    #[serde(default)]
    pub actor: Option<String>,
    pub object: Option<InboxObject>,
    // Forma tolerante: a veces el objeto llega "aplanado" en la actividad.
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default, rename = "attributedTo")]
    pub attributed_to: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub published: Option<String>,
    #[serde(default, rename = "inReplyTo")]
    pub in_reply_to: Option<InReplyTo>,
}

#[derive(Debug, Deserialize)]
pub struct InboxObject {
    #[serde(rename = "type", default)]
    pub object_type: Option<String>,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default, rename = "attributedTo")]
    pub attributed_to: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub published: Option<String>,
    #[serde(default, rename = "inReplyTo")]
    pub in_reply_to: Option<InReplyTo>,
}

/// `inReplyTo` puede llegar como string, como array de strings, o ausente.
#[derive(Debug, Deserialize, Clone)]
#[serde(untagged)]
pub enum InReplyTo {
    One(String),
    Many(Vec<String>),
}

impl InReplyTo {
    fn into_vec(self) -> Vec<String> {
        match self {
            Self::One(s) => vec![s],
            Self::Many(v) => v,
        }
    }
}

/// Nota "efectiva" extraída de la actividad.
struct EffectiveNote<'a> {
    id: Option<&'a String>,
    attributed_to: Option<&'a String>,
    content: Option<&'a String>,
    published: Option<&'a String>,
    in_reply_to: Option<&'a InReplyTo>,
}

#[derive(Debug)]
struct ResolvedTarget {
    episode_id: i64,
}

/// POST /inbox
pub async fn handle_inbox(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(activity): Json<InboxActivity>,
) -> Response {
    if !headers.contains_key("signature") {
        warn!(
            "inbox: actividad recibida sin cabecera Signature (verificación de firma pendiente - deuda T5.5)"
        );
    }

    let note = match extract_note(&activity) {
        Some(n) => n,
        None => {
            // Announce u otro tipo no soportado: responder 202 sin persistir.
            return StatusCode::ACCEPTED.into_response();
        }
    };

    let in_reply_to = note
        .in_reply_to
        .cloned()
        .map(|ireply| ireply.into_vec())
        .unwrap_or_default();

    let Some(target) = resolve_target(&state, &in_reply_to).await else {
        // Sin match local: se ignora de forma idempotente y segura.
        return StatusCode::ACCEPTED.into_response();
    };

    let ap_note = ActivityPubNote {
        id: note
            .id
            .cloned()
            .or_else(|| activity.id.clone())
            .unwrap_or_default(),
        note_type: Some("Note".to_string()),
        attributed_to: note
            .attributed_to
            .cloned()
            .or_else(|| activity.actor.clone())
            .unwrap_or_default(),
        content: note.content.cloned().unwrap_or_default(),
        published: note.published.cloned().unwrap_or_default(),
        in_reply_to: in_reply_to.first().cloned(),
    };

    // Dedupe/creación delegada al repo (inserta Approved).
    match comment_repo::create_from_activitypub(&state.db.write_pool, target.episode_id, &ap_note)
        .await
    {
        Ok(_) => StatusCode::OK.into_response(),
        Err(e) => {
            warn!(error = %e, "inbox: no se pudo persistir comentario federado");
            StatusCode::ACCEPTED.into_response()
        }
    }
}

async fn resolve_target(state: &Arc<AppState>, in_reply_to: &[String]) -> Option<ResolvedTarget> {
    for raw in in_reply_to {
        if let Some(target) = resolve_single_url(state, raw).await {
            return Some(target);
        }
    }
    None
}

async fn resolve_single_url(state: &Arc<AppState>, raw: &str) -> Option<ResolvedTarget> {
    let path = normalize_to_path(raw)?;
    let segments: Vec<&str> = path
        .trim_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();

    match segments.as_slice() {
        // /{series_slug}/{identifier}/ => episodio
        [series_slug, identifier] => resolve_episode_target(state, series_slug, identifier).await,
        // /{series_slug}/ => intro de serie (virtual episode 0)
        [series_slug] => resolve_series_intro_target(state, series_slug).await,
        _ => None,
    }
}

fn normalize_to_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Acepta URL absoluta o path relativo.
    let path = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let without_scheme = trimmed.split_once("://").map(|(_, s)| s).unwrap_or(trimmed);
        let slash_idx = without_scheme.find('/')?;
        without_scheme[slash_idx..].to_string()
    } else if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    };

    // Quitar query/fragment
    let path = path.split('?').next().unwrap_or(&path);
    let path = path.split('#').next().unwrap_or(path);
    if path.is_empty() {
        return None;
    }
    // Normalizar a forma con trailing slash para comparar de forma estable.
    let mut p = path.to_string();
    if !p.ends_with('/') {
        p.push('/');
    }
    Some(p)
}

async fn resolve_episode_target(
    state: &Arc<AppState>,
    series_slug: &str,
    identifier: &str,
) -> Option<ResolvedTarget> {
    if is_reserved_slug(series_slug) {
        return None;
    }

    let series = crate::content::series_repo::get_by_slug(&state.db.read_pool, series_slug)
        .await
        .ok()?;
    if series.status != SeriesStatus::Published {
        return None;
    }

    let episode = resolve_episode(state, series.id, identifier).await.ok()??;
    if episode.status != EpisodeStatus::Published {
        return None;
    }

    Some(ResolvedTarget {
        episode_id: episode.id,
    })
}

async fn resolve_series_intro_target(
    state: &Arc<AppState>,
    series_slug: &str,
) -> Option<ResolvedTarget> {
    if is_reserved_slug(series_slug) {
        return None;
    }
    let series = crate::content::series_repo::get_by_slug(&state.db.read_pool, series_slug)
        .await
        .ok()?;
    if series.status != SeriesStatus::Published {
        return None;
    }
    if !series.allow_comments_on_intro {
        return None;
    }
    // Episodio virtual 0 según spec (sin fila real en episodes).
    // El repo `create_from_activitypub` permite episode_id=0 al setear parent_id=NULL.
    Some(ResolvedTarget { episode_id: 0 })
}

async fn resolve_episode(
    state: &Arc<AppState>,
    series_id: i64,
    identifier: &str,
) -> crate::error::AppResult<Option<crate::models::episode::Episode>> {
    if let Ok(num) = identifier.parse::<i32>() {
        match crate::content::episode_repo::get_by_number(&state.db.read_pool, series_id, num).await
        {
            Ok(ep) => return Ok(Some(ep)),
            Err(crate::error::AppError::NotFound(_)) => { /* fallback a slug */ }
            Err(e) => return Err(e),
        }
        match crate::content::episode_repo::get_by_slug(&state.db.read_pool, series_id, identifier)
            .await
        {
            Ok(ep) => return Ok(Some(ep)),
            Err(crate::error::AppError::NotFound(_)) => return Ok(None),
            Err(e) => return Err(e),
        }
    }

    match crate::content::episode_repo::get_by_slug(&state.db.read_pool, series_id, identifier)
        .await
    {
        Ok(ep) => Ok(Some(ep)),
        Err(crate::error::AppError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

fn is_reserved_slug(slug: &str) -> bool {
    matches!(
        slug,
        "page"
            | "post"
            | "note"
            | "tutorial"
            | "software"
            | "category"
            | "tag"
            | "series"
            | "search"
            | "static"
            | "media"
            | "admin"
            | "mcp"
            | "api"
            | "health"
            | "sitemap.xml"
            | "sitemap"
            | "robots.txt"
            | "feed.xml"
            | "atom.xml"
            | "inbox"
    )
}

fn extract_note(activity: &InboxActivity) -> Option<EffectiveNote<'_>> {
    let act_type = activity.activity_type.as_deref().unwrap_or("");

    // Caso principal: Create + object Note
    if act_type.eq_ignore_ascii_case("Create") {
        if let Some(obj) = &activity.object {
            let obj_type = obj.object_type.as_deref().unwrap_or("Note");
            if obj_type.eq_ignore_ascii_case("Note") {
                return Some(EffectiveNote {
                    id: obj.id.as_ref().or(activity.id.as_ref()),
                    attributed_to: obj
                        .attributed_to
                        .as_ref()
                        .or(activity.attributed_to.as_ref())
                        .or(activity.actor.as_ref()),
                    content: obj.content.as_ref().or(activity.content.as_ref()),
                    published: obj.published.as_ref().or(activity.published.as_ref()),
                    in_reply_to: obj.in_reply_to.as_ref().or(activity.in_reply_to.as_ref()),
                });
            }
            // Create con objeto no-Note -> ignorar.
            return None;
        }
        // Create sin object pero con campos aplanados tipo Note (tolerante).
        if activity.content.is_some() || activity.in_reply_to.is_some() {
            return Some(EffectiveNote {
                id: activity.id.as_ref(),
                attributed_to: activity.attributed_to.as_ref().or(activity.actor.as_ref()),
                content: activity.content.as_ref(),
                published: activity.published.as_ref(),
                in_reply_to: activity.in_reply_to.as_ref(),
            });
        }
        return None;
    }

    // Tolerante: si llega un Note directo (sin wrapper Create).
    if act_type.eq_ignore_ascii_case("Note") {
        return Some(EffectiveNote {
            id: activity.id.as_ref(),
            attributed_to: activity.attributed_to.as_ref().or(activity.actor.as_ref()),
            content: activity.content.as_ref(),
            published: activity.published.as_ref(),
            in_reply_to: activity.in_reply_to.as_ref(),
        });
    }

    None
}

#[cfg(test)]
mod tests {
    use super::is_reserved_slug;

    /// issue #115 (fix-podcast-reserved-slug): "podcast" NO debe estar en la
    /// lista de slugs reservados — una serie publicada con slug "podcast" debe
    /// poder resolverse por el resolutor genérico. RED hasta que se retire.
    #[test]
    fn podcast_slug_is_not_reserved() {
        assert!(
            !is_reserved_slug("podcast"),
            "\"podcast\" must not be a reserved slug (issue #115)"
        );
    }

    /// "search" sí debe permanecer reservado (ruta literal /search/).
    #[test]
    fn search_slug_remains_reserved() {
        assert!(
            is_reserved_slug("search"),
            "\"search\" must remain a reserved slug"
        );
    }
}
