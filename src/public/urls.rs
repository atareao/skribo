//! Fuente única de verdad de las URLs públicas.
//!
//! El esquema es homogéneo (`/<serie>/`, `/<slug>/`, `/<serie>/<id>/`) y los
//! generadores JSON-LD (`src/json_ld.rs` y el legacy `src/public/seo.rs`)
//! deben consumir de aquí.

/// Canonical public URL for an episode (single source of truth).
///
/// Formula: `/<series>/<identifier>/` where `identifier` = `slug` if non-empty,
/// else the numeric `number`. The scheme is homogeneous across series types
/// (post/podcast/show); the `number` is the stable fallback when there is no slug.
pub(crate) fn episode_public_url(
    series_slug: &str,
    episode_slug: &str,
    episode_number: i32,
) -> String {
    let id = if episode_slug.is_empty() {
        episode_number.to_string()
    } else {
        episode_slug.to_string()
    };
    format!("/{series_slug}/{id}/")
}

/// Canonical public URL for a page (episode without series).
///
/// Formula: `/<slug>/` where `slug` is the episode slug (no series prefix).
#[allow(dead_code)]
pub fn page_public_url(episode_slug: &str) -> String {
    format!("/{}/", episode_slug.trim_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::episode_public_url;

    #[test]
    fn episode_public_url_uses_slug_when_present() {
        // post/blog
        assert_eq!(
            episode_public_url("mi-blog", "hola-mundo", 1),
            "/mi-blog/hola-mundo/"
        );
        // podcast
        assert_eq!(
            episode_public_url("mi-podcast", "episodio-piloto", 3),
            "/mi-podcast/episodio-piloto/"
        );
        // show
        assert_eq!(
            episode_public_url("mi-show", "capitulo-1", 2),
            "/mi-show/capitulo-1/"
        );
    }

    #[test]
    fn episode_public_url_falls_back_to_number_when_slug_empty() {
        assert_eq!(episode_public_url("mi-podcast", "", 7), "/mi-podcast/7/");
        assert_eq!(episode_public_url("mi-blog", "", 0), "/mi-blog/0/");
    }
}
