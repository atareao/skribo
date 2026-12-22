//! Redirect repository: CRUD + pattern resolution.
//! Uses sqlx raw queries (no macros) following project patterns.

#![allow(dead_code)]

use sqlx::{Row, SqlitePool};

use crate::error::{AppError, AppResult};

/// Redirect row matching the migrated `redirects` table.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RedirectEntry {
    pub id: String,
    pub from_path: String,
    pub to_path: String,
    pub status_code: i64,
    pub created_at: String,
    pub updated_at: String,
    pub series_id: Option<i64>,
    pub pattern: Option<String>,
    pub hits: i64,
}

/// Payload for creating/updating a redirect entry.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct NewRedirectEntry {
    pub from_path: String,
    pub to_path: String,
    #[serde(default = "default_redirect_status_code")]
    pub status_code: i64,
    #[serde(default)]
    pub series_id: Option<i64>,
    #[serde(default)]
    pub pattern: Option<String>,
}

fn default_redirect_status_code() -> i64 {
    301
}

/// Result of resolving a redirect for a request path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRedirect {
    pub to_path: String,
    pub status_code: i64,
    pub redirect_id: String,
}

const REDIRECT_COLUMNS: &str =
    "id, from_path, to_path, status_code, created_at, updated_at, series_id, pattern, hits";

fn now_utc() -> String {
    chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn is_valid_redirect_status_code(code: i64) -> bool {
    matches!(code, 301 | 302 | 307 | 308)
}

fn normalize_path(raw: &str) -> String {
    raw.trim().to_string()
}

fn validate_entry_input(input: &NewRedirectEntry) -> AppResult<()> {
    if input.from_path.as_bytes().contains(&b'\r') || input.from_path.as_bytes().contains(&b'\n') {
        return Err(AppError::Validation(
            "from_path no puede contener CR/LF".to_string(),
        ));
    }
    if input.to_path.as_bytes().contains(&b'\r') || input.to_path.as_bytes().contains(&b'\n') {
        return Err(AppError::Validation(
            "Destino no seguro: to_path no puede contener CR/LF".to_string(),
        ));
    }

    let from = input.from_path.trim();
    let to = input.to_path.trim();
    let has_pattern = input
        .pattern
        .as_deref()
        .map(str::trim)
        .is_some_and(|p| !p.is_empty());

    if !has_pattern && !crate::public::redirects::is_safe_redirect_target(from) {
        return Err(AppError::Validation(
            "from_path no es un path same-site seguro: debe ser un path relativo que empiece por '/'"
                .to_string(),
        ));
    }
    if has_pattern && from.is_empty() {
        return Err(AppError::Validation("from_path es requerido".to_string()));
    }

    // For patterned targets: validate the skeleton (strip {..} tokens) with is_safe_redirect_target
    // AND keep has_pattern_target as an additional requirement.
    if has_placeholder_tokens(to) {
        let skeleton = strip_placeholder_tokens(to);
        if !crate::public::redirects::is_safe_redirect_target(&skeleton) {
            return Err(AppError::Validation(
                "Destino no seguro: to_path skeleton no es un path relativo same-site".to_string(),
            ));
        }
        // Also keep has_pattern_target as additional requirement (not a substitute).
        if !has_pattern_target(to) {
            return Err(AppError::Validation(
                "Destino no seguro: to_path debe empezar por '/' y no por '//'".to_string(),
            ));
        }
    } else if !crate::public::redirects::is_safe_redirect_target(to) {
        return Err(AppError::Validation(
            "Destino no seguro: to_path debe ser un path relativo same-site".to_string(),
        ));
    } else if !has_pattern_target(to) {
        // No placeholders but still enforce leading-slash check for patterned entries.
        if has_pattern {
            return Err(AppError::Validation(
                "Destino no seguro: to_path debe empezar por '/'".to_string(),
            ));
        }
    }

    if !has_pattern && crate::public::redirects::is_self_loop(from, to) {
        return Err(AppError::Validation(
            "Self-loop detectado: from_path y to_path resuelven al mismo path".to_string(),
        ));
    }
    if !is_valid_redirect_status_code(input.status_code) {
        return Err(AppError::Validation(
            "status_code inválido: debe ser 301, 302, 307 o 308".to_string(),
        ));
    }
    Ok(())
}

/// A pattern target like `/blog/{slug}/` is safe structurally; we allow `{...}` placeholders.
fn has_pattern_target(to: &str) -> bool {
    let trimmed = to.trim();
    if !trimmed.starts_with('/') {
        return false;
    }
    // Reject protocol-relative and control chars, but allow braces for placeholders.
    if trimmed.starts_with("//") {
        return false;
    }
    !trimmed
        .as_bytes()
        .iter()
        .any(|b| *b == b'\r' || *b == b'\n')
}

fn has_placeholder_tokens(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            if let Some(rel_end) = s[i + 1..].find('}') {
                let name = &s[i + 1..i + 1 + rel_end];
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return true;
                }
                i += 1 + rel_end + 1;
                continue;
            }
        }
        i += 1;
    }
    false
}

fn strip_placeholder_tokens(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            if let Some(rel_end) = s[i + 1..].find('}') {
                let name = &s[i + 1..i + 1 + rel_end];
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    out.push('X');
                    i += 1 + rel_end + 1;
                    continue;
                }
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

fn map_db_error(e: sqlx::Error) -> AppError {
    if let Some(db_err) = e.as_database_error() {
        let msg = db_err.message();
        let is_unique = db_err.kind() == sqlx::error::ErrorKind::UniqueViolation
            || db_err.code().is_some_and(|c| c == "2067")
            || (msg.contains("UNIQUE") && msg.contains("from_path"));
        if is_unique {
            return AppError::Conflict("from_path ya existe".to_string());
        }
    }
    AppError::Database(e)
}

fn row_to_entry(row: &sqlx::sqlite::SqliteRow) -> RedirectEntry {
    RedirectEntry {
        id: row.try_get("id").unwrap_or_default(),
        from_path: row.try_get("from_path").unwrap_or_default(),
        to_path: row.try_get("to_path").unwrap_or_default(),
        status_code: row.try_get("status_code").unwrap_or(301),
        created_at: row.try_get("created_at").unwrap_or_default(),
        updated_at: row.try_get("updated_at").unwrap_or_default(),
        series_id: row.try_get("series_id").ok().flatten(),
        pattern: row.try_get("pattern").ok().flatten(),
        hits: row.try_get::<i64, _>("hits").unwrap_or(0),
    }
}

/// Creates a redirect entry (supports series_id + pattern).
pub async fn create(pool: &SqlitePool, input: &NewRedirectEntry) -> AppResult<RedirectEntry> {
    validate_entry_input(input)?;
    let from = normalize_path(&input.from_path);
    let to = normalize_path(&input.to_path);
    let pattern = input
        .pattern
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(ToOwned::to_owned);

    let id = uuid::Uuid::now_v7().to_string();
    let now = now_utc();

    let result = sqlx::query(
        "INSERT INTO redirects (id, from_path, to_path, status_code, created_at, updated_at, series_id, pattern) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&from)
    .bind(&to)
    .bind(input.status_code)
    .bind(&now)
    .bind(&now)
    .bind(input.series_id)
    .bind(&pattern)
    .execute(pool)
    .await;

    if let Err(e) = result {
        return Err(map_db_error(e));
    }

    get_by_id(pool, &id).await
}

/// Gets a redirect entry by id.
pub async fn get_by_id(pool: &SqlitePool, id: &str) -> AppResult<RedirectEntry> {
    let sql = format!("SELECT {REDIRECT_COLUMNS} FROM redirects WHERE id = ?");
    let row = sqlx::query(&sql)
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    match row {
        Some(r) => Ok(row_to_entry(&r)),
        None => Err(AppError::NotFound(format!("redirect {id} no encontrado"))),
    }
}

/// Lists redirect entries, optionally filtered by series_id.
/// - `None` => all redirects
/// - `Some(sid)` => only redirects for that series
pub async fn list(pool: &SqlitePool, series_id: Option<i64>) -> AppResult<Vec<RedirectEntry>> {
    let (sql, bind_series) = match series_id {
        Some(_) => (
            format!(
                "SELECT {REDIRECT_COLUMNS} FROM redirects WHERE series_id = ? ORDER BY created_at DESC, id DESC"
            ),
            true,
        ),
        None => (
            format!("SELECT {REDIRECT_COLUMNS} FROM redirects ORDER BY created_at DESC, id DESC"),
            false,
        ),
    };

    let mut q = sqlx::query(&sql);
    if bind_series {
        if let Some(sid) = series_id {
            q = q.bind(sid);
        }
    }
    let rows = q.fetch_all(pool).await.map_err(AppError::Database)?;
    Ok(rows.iter().map(row_to_entry).collect())
}

/// Updates a redirect entry.
pub async fn update(
    pool: &SqlitePool,
    id: &str,
    input: &NewRedirectEntry,
) -> AppResult<RedirectEntry> {
    validate_entry_input(input)?;
    let _ = get_by_id(pool, id).await?;
    let from = normalize_path(&input.from_path);
    let to = normalize_path(&input.to_path);
    let pattern = input
        .pattern
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(ToOwned::to_owned);
    let now = now_utc();

    let result = sqlx::query(
        "UPDATE redirects SET from_path = ?, to_path = ?, status_code = ?, updated_at = ?, series_id = ?, pattern = ? WHERE id = ?",
    )
    .bind(&from)
    .bind(&to)
    .bind(input.status_code)
    .bind(&now)
    .bind(input.series_id)
    .bind(&pattern)
    .bind(id)
    .execute(pool)
    .await;

    if let Err(e) = result {
        return Err(map_db_error(e));
    }

    get_by_id(pool, id).await
}

/// Deletes a redirect entry.
pub async fn delete(pool: &SqlitePool, id: &str) -> AppResult<()> {
    let _ = get_by_id(pool, id).await?;
    sqlx::query("DELETE FROM redirects WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::Database)?;
    Ok(())
}

/// Lists redirect entries with SQL pagination.
/// Returns `(items, total_count)`.
pub async fn list_paginated(
    pool: &SqlitePool,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<RedirectEntry>, i64)> {
    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM redirects")
        .fetch_one(pool)
        .await
        .map_err(AppError::Database)?;

    let sql = format!(
        "SELECT {REDIRECT_COLUMNS} FROM redirects ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?"
    );
    let rows = sqlx::query(&sql)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(AppError::Database)?;

    let items = rows.iter().map(row_to_entry).collect();
    Ok((items, total))
}

/// Records a public hit for a redirect (increments hits by 1).
pub async fn record_hit(pool: &SqlitePool, id: &str) -> AppResult<()> {
    sqlx::query("UPDATE redirects SET hits = hits + 1 WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::Database)?;
    Ok(())
}

/// Resolves a request path against a set of redirect entries.
///
/// Priority (per spec):
/// 1. Series-specific entries for the request's series (`series_id == request_series_id`)
/// 2. Global entries (`series_id` is None)
/// 3. Series-specific entries for other series (lowest priority; only as fallback)
///
/// When `request_series_id` is `None`, globals are preferred over any series-specific
/// entry so an unrelated series redirect cannot outrank a global one.
///
/// Within each group, a more specific match wins:
/// - exact `from_path` match is preferred over pattern match
/// - longer patterns (more literal segments) are preferred over shorter ones
///
/// Pattern tokens supported in `pattern` and substituted into `to_path`:
/// `{number}`, `{slug}`, `{season}`, `{series_slug}`.
///
/// Only tokens captured from the request path are substituted. If the final
/// `to_path` still contains unresolved `{...}` placeholders, this pure resolver
/// returns `None` (use `resolve_redirect_with_db` for cross-field resolution).
pub fn resolve_redirect(
    entries: &[RedirectEntry],
    path: &str,
    request_series_id: Option<i64>,
) -> Option<ResolvedRedirect> {
    let normalized = normalize_request_path(path);

    let mut preferred: Vec<&RedirectEntry> = Vec::new();
    let mut global: Vec<&RedirectEntry> = Vec::new();
    let mut other_series: Vec<&RedirectEntry> = Vec::new();

    for e in entries {
        match (request_series_id, e.series_id) {
            (Some(req_sid), Some(sid)) if sid == req_sid => preferred.push(e),
            (_, None) => global.push(e),
            _ => other_series.push(e),
        }
    }

    // Stable ordering by specificity within each group.
    sort_by_specificity(&mut preferred);
    sort_by_specificity(&mut global);
    sort_by_specificity(&mut other_series);

    for entry in preferred
        .iter()
        .chain(global.iter())
        .chain(other_series.iter())
    {
        if let Some(to_path) = match_entry(entry, &normalized) {
            if has_unresolved_tokens(&to_path) {
                // Cross-field patterns (e.g. number->slug) require DB-aware resolution.
                continue;
            }
            return Some(ResolvedRedirect {
                to_path,
                status_code: entry.status_code,
                redirect_id: entry.id.clone(),
            });
        }
    }

    None
}

fn normalize_request_path(path: &str) -> String {
    if path.is_empty() {
        return "/".to_string();
    }
    path.to_string()
}

fn sort_by_specificity(entries: &mut [&RedirectEntry]) {
    entries.sort_by(|a, b| {
        let a_exact = a
            .pattern
            .as_deref()
            .map(str::trim)
            .is_none_or(|p| p.is_empty());
        let b_exact = b
            .pattern
            .as_deref()
            .map(str::trim)
            .is_none_or(|p| p.is_empty());
        // Exact matches before pattern matches.
        match (a_exact, b_exact) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => {
                // More literal chars / longer pattern = more specific.
                let a_spec = specificity_score(a);
                let b_spec = specificity_score(b);
                b_spec.cmp(&a_spec)
            }
        }
    });
}

fn specificity_score(entry: &RedirectEntry) -> usize {
    let source = entry
        .pattern
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .unwrap_or(entry.from_path.as_str());
    // Count literal (non-placeholder) characters as specificity.
    source
        .replace("{number}", "")
        .replace("{slug}", "")
        .replace("{season}", "")
        .replace("{series_slug}", "")
        .len()
}

fn match_entry(entry: &RedirectEntry, request_path: &str) -> Option<String> {
    let pattern = entry
        .pattern
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty());

    match pattern {
        None => {
            // Exact from_path match.
            if paths_match(&entry.from_path, request_path) {
                Some(entry.to_path.clone())
            } else {
                None
            }
        }
        Some(pat) => {
            if let Some(captures) = match_pattern(pat, request_path, &entry.from_path) {
                return Some(substitute_tokens(&entry.to_path, &captures));
            }
            // Fallback: exact from_path match even if a configured pattern doesn't match.
            if paths_match(&entry.from_path, request_path) {
                return Some(entry.to_path.clone());
            }
            None
        }
    }
}

fn paths_match(from_path: &str, request_path: &str) -> bool {
    let a = from_path.trim();
    let b = request_path.trim();
    if a == b {
        return true;
    }
    // Tolerate trailing-slash difference for matching.
    normalize_trailing_slash(a) == normalize_trailing_slash(b)
}

fn normalize_trailing_slash(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed == "/" {
        return "/".to_string();
    }
    format!("{}/", trimmed.trim_end_matches('/'))
}

/// Captured token values from a pattern match.
#[derive(Debug, Clone, Default)]
struct Captures {
    number: Option<String>,
    slug: Option<String>,
    season: Option<String>,
    series_slug: Option<String>,
}

impl Captures {
    fn get(&self, name: &str) -> Option<&str> {
        match name {
            "number" => self.number.as_deref(),
            "slug" => self.slug.as_deref(),
            "season" => self.season.as_deref(),
            "series_slug" => self.series_slug.as_deref(),
            _ => None,
        }
    }

    fn set(&mut self, name: &str, value: String) {
        match name {
            "number" => self.number = Some(value),
            "slug" => self.slug = Some(value),
            "season" => self.season = Some(value),
            "series_slug" => self.series_slug = Some(value),
            _ => {}
        }
    }
}

/// Matches a request path against a pattern.
///
/// The pattern can be:
/// - an absolute-like path pattern (starts with `/`): matched against the full request path
/// - a relative tail pattern (e.g. `episodio/{number}`): matched against the request path
///   segments (the tail must match at a segment boundary), using `from_path` as an anchor
///   when it provides a concrete prefix.
///
/// Returns captured token values on success.
fn match_pattern(pattern: &str, request_path: &str, from_path: &str) -> Option<Captures> {
    let pat = pattern.trim();
    let req = request_path.trim();

    // If pattern is absolute (starts with '/'), match against full request path.
    if pat.starts_with('/') {
        return match_segments(pat, req);
    }

    // Relative pattern: try to match as a tail of the request path.
    // Also try matching against from_path's structure: if from_path contains the
    // literal prefix and pattern describes the tail, combine.
    // Strategy 1: see if request_path ends with the pattern shape.
    if let Some(caps) = match_tail_pattern(pat, req) {
        return Some(caps);
    }

    // Strategy 2: if from_path is absolute, try matching pattern against
    // the portion of request_path that corresponds to from_path's tail.
    if from_path.starts_with('/') {
        if let Some(caps) = match_tail_pattern(pat, from_path) {
            // from_path matched the pattern shape; ensure request_path also matches same shape.
            if paths_match(from_path, req) {
                return Some(caps);
            }
        }
    }

    None
}

fn match_tail_pattern(pattern: &str, request_path: &str) -> Option<Captures> {
    let req_segments: Vec<&str> = request_path
        .trim_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    let pat_segments: Vec<&str> = pattern
        .trim_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();

    if pat_segments.is_empty() || pat_segments.len() > req_segments.len() {
        return None;
    }

    // Try to align pattern at every possible position (prefer rightmost/last match
    // only when anchored? No - prefer the match that consumes a clear tail; use last).
    // We check from the end so `/podcast/atareao/episodio/42/` matches `episodio/{number}`.
    let start = req_segments.len() - pat_segments.len();
    let window = &req_segments[start..];
    match_segment_slices(&pat_segments, window)
}

fn match_segments(pattern: &str, request_path: &str) -> Option<Captures> {
    let pat_segments: Vec<&str> = pattern
        .trim_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    let req_segments: Vec<&str> = request_path
        .trim_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    if pat_segments.len() != req_segments.len() {
        return None;
    }
    match_segment_slices(&pat_segments, &req_segments)
}

fn match_segment_slices(pat_segments: &[&str], req_segments: &[&str]) -> Option<Captures> {
    if pat_segments.len() != req_segments.len() {
        return None;
    }
    let mut captures = Captures::default();
    for (pat, req) in pat_segments.iter().zip(req_segments.iter()) {
        if let Some(name) = placeholder_name(pat) {
            if req.is_empty() {
                return None;
            }
            // Basic validation: number/season must be numeric.
            if (name == "number" || name == "season") && !req.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            captures.set(name, (*req).to_string());
        } else if *pat != *req {
            return None;
        }
    }
    Some(captures)
}

fn placeholder_name(segment: &str) -> Option<&str> {
    let trimmed = segment.trim();
    if trimmed.starts_with('{') && trimmed.ends_with('}') && trimmed.len() > 2 {
        let name = &trimmed[1..trimmed.len() - 1];
        match name {
            "number" | "slug" | "season" | "series_slug" => Some(name),
            _ => None,
        }
    } else {
        None
    }
}

fn substitute_tokens(template: &str, captures: &Captures) -> String {
    let mut out = template.to_string();
    for key in ["number", "slug", "season", "series_slug"] {
        let placeholder = format!("{{{key}}}");
        if out.contains(&placeholder) {
            if let Some(value) = captures.get(key) {
                out = out.replace(&placeholder, value);
            }
        }
    }
    out
}

/// Resolves a redirect using DB lookups for dynamic tokens when needed.
///
/// This extends `resolve_redirect` by filling unresolved placeholders:
/// - `{slug}` can be resolved from captured `{number}` (+ series_id)
/// - `{number}` can be resolved from captured `{slug}` (+ series_id)
/// - `{season}` can be resolved from episode metadata when number/slug known
///
/// The request's series is derived from the path (by matching known series slugs)
/// so series-specific redirects for a different series cannot outrank a global one.
///
/// If resolution fails (missing episode/series), returns `Ok(None)` so the
/// middleware can continue to the next handler (404) without a redirect loop.
pub async fn resolve_redirect_with_db(
    pool: &SqlitePool,
    entries: &[RedirectEntry],
    path: &str,
) -> AppResult<Option<ResolvedRedirect>> {
    let request_series_id = derive_series_id_from_path(pool, path).await;
    resolve_redirect_with_db_for_series(pool, entries, path, request_series_id).await
}

/// Like `resolve_redirect_with_db` but with an explicit request series context.
pub async fn resolve_redirect_with_db_for_series(
    pool: &SqlitePool,
    entries: &[RedirectEntry],
    path: &str,
    request_series_id: Option<i64>,
) -> AppResult<Option<ResolvedRedirect>> {
    let normalized = normalize_request_path(path);

    let mut preferred: Vec<&RedirectEntry> = Vec::new();
    let mut global: Vec<&RedirectEntry> = Vec::new();
    let mut other_series: Vec<&RedirectEntry> = Vec::new();

    for e in entries {
        match (request_series_id, e.series_id) {
            (Some(req_sid), Some(sid)) if sid == req_sid => preferred.push(e),
            (_, None) => global.push(e),
            _ => other_series.push(e),
        }
    }
    sort_by_specificity(&mut preferred);
    sort_by_specificity(&mut global);
    sort_by_specificity(&mut other_series);

    for entry in preferred
        .iter()
        .chain(global.iter())
        .chain(other_series.iter())
    {
        let pattern = entry
            .pattern
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty());
        let matched = match pattern {
            None => {
                if paths_match(&entry.from_path, &normalized) {
                    Some((entry.to_path.clone(), Captures::default()))
                } else {
                    None
                }
            }
            Some(pat) => match_pattern(pat, &normalized, &entry.from_path)
                .map(|caps| (substitute_tokens(&entry.to_path, &caps), caps)),
        };

        let Some((mut to_path, caps)) = matched else {
            continue;
        };

        if has_unresolved_tokens(&to_path) {
            match resolve_unresolved_tokens(pool, entry.series_id, &to_path, &caps).await {
                Ok(Some(resolved)) => to_path = resolved,
                Ok(None) => continue, // cannot resolve; try next entry / fall through
                Err(e) => return Err(e),
            }
        }

        // Safety: never redirect to a target that still has unresolved placeholders.
        if has_unresolved_tokens(&to_path) {
            continue;
        }

        // Safety: never emit a redirect to an unsafe target.
        if !crate::public::redirects::is_safe_redirect_target(&to_path) {
            continue;
        }

        return Ok(Some(ResolvedRedirect {
            to_path,
            status_code: entry.status_code,
            redirect_id: entry.id.clone(),
        }));
    }

    Ok(None)
}

async fn derive_series_id_from_path(pool: &SqlitePool, path: &str) -> Option<i64> {
    let normalized = normalize_request_path(path);
    let rows = sqlx::query("SELECT id, slug FROM series")
        .fetch_all(pool)
        .await
        .ok()?;
    let mut best: Option<(i64, usize)> = None;
    for r in &rows {
        let id: i64 = r.try_get("id").ok()?;
        let slug: String = r.try_get("slug").unwrap_or_default();
        let slug = slug.trim().trim_matches('/');
        if slug.is_empty() {
            continue;
        }
        let needle = format!("/{slug}/");
        let matches = normalized.contains(&needle)
            || normalized == format!("/{slug}")
            || normalized == needle;
        if matches {
            let len = slug.len();
            if best.is_none_or(|(_, l)| len > l) {
                best = Some((id, len));
            }
        }
    }
    best.map(|(id, _)| id)
}

fn has_unresolved_tokens(s: &str) -> bool {
    ["{number}", "{slug}", "{season}", "{series_slug}"]
        .iter()
        .any(|t| s.contains(t))
}

async fn resolve_unresolved_tokens(
    pool: &SqlitePool,
    series_id: Option<i64>,
    to_path: &str,
    captures: &Captures,
) -> AppResult<Option<String>> {
    let mut resolved = to_path.to_string();
    let mut caps = captures.clone();

    // Resolve series_slug from series_id if needed.
    if resolved.contains("{series_slug}") {
        if let Some(sid) = series_id {
            if let Some(slug) = lookup_series_slug(pool, sid).await? {
                caps.series_slug = Some(slug);
            }
        }
    }

    // Resolve slug/number/season via episode lookup when we have series_id + one identifier.
    let needs_slug = resolved.contains("{slug}") && caps.slug.is_none();
    let needs_number = resolved.contains("{number}") && caps.number.is_none();
    let needs_season = resolved.contains("{season}") && caps.season.is_none();

    if needs_slug || needs_number || needs_season {
        if let Some(sid) = series_id {
            if let Some(ep) = lookup_episode_for_caps(pool, sid, &caps).await? {
                if caps.slug.is_none() {
                    caps.slug = Some(ep.slug);
                }
                if caps.number.is_none() {
                    caps.number = Some(ep.number.to_string());
                }
                if caps.season.is_none() {
                    caps.season = Some(ep.season.to_string());
                }
            } else {
                return Ok(None);
            }
        } else {
            // No series context: cannot resolve episode-dependent tokens.
            return Ok(None);
        }
    }

    resolved = substitute_tokens(&resolved, &caps);
    if has_unresolved_tokens(&resolved) {
        Ok(None)
    } else {
        Ok(Some(resolved))
    }
}

#[derive(Debug, Clone)]
struct EpisodeLookup {
    slug: String,
    number: i32,
    season: i16,
}

async fn lookup_episode_for_caps(
    pool: &SqlitePool,
    series_id: i64,
    caps: &Captures,
) -> AppResult<Option<EpisodeLookup>> {
    if let Some(num_str) = caps.number.as_deref() {
        let num: i32 = match num_str.parse() {
            Ok(n) => n,
            Err(_) => return Ok(None),
        };
        let row = sqlx::query(
            "SELECT slug, number, season FROM episodes WHERE series_id = ? AND number = ? LIMIT 1",
        )
        .bind(series_id)
        .bind(num)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
        return Ok(row.map(|r| EpisodeLookup {
            slug: r.try_get("slug").unwrap_or_default(),
            number: r.try_get("number").unwrap_or(0),
            season: r.try_get("season").unwrap_or(1),
        }));
    }

    if let Some(slug) = caps.slug.as_deref() {
        let row = sqlx::query(
            "SELECT slug, number, season FROM episodes WHERE series_id = ? AND slug = ? LIMIT 1",
        )
        .bind(series_id)
        .bind(slug)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
        return Ok(row.map(|r| EpisodeLookup {
            slug: r.try_get("slug").unwrap_or_default(),
            number: r.try_get("number").unwrap_or(0),
            season: r.try_get("season").unwrap_or(1),
        }));
    }

    Ok(None)
}

async fn lookup_series_slug(pool: &SqlitePool, series_id: i64) -> AppResult<Option<String>> {
    let row = sqlx::query("SELECT slug FROM series WHERE id = ? LIMIT 1")
        .bind(series_id)
        .fetch_optional(pool)
        .await
        .map_err(AppError::Database)?;
    Ok(row.map(|r| r.try_get("slug").unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(
        id: &str,
        from_path: &str,
        to_path: &str,
        status_code: i64,
        series_id: Option<i64>,
        pattern: Option<&str>,
    ) -> RedirectEntry {
        RedirectEntry {
            id: id.to_string(),
            from_path: from_path.to_string(),
            to_path: to_path.to_string(),
            status_code,
            created_at: "2026-01-01 00:00:00".to_string(),
            updated_at: "2026-01-01 00:00:00".to_string(),
            series_id,
            pattern: pattern.map(str::to_string),
            hits: 0,
        }
    }

    #[test]
    fn resolve_global_exact_redirect_returns_target_and_status() {
        let entries = vec![make_entry(
            "r1",
            "/viejo-post/",
            "/blog/nuevo-post/",
            301,
            None,
            None,
        )];

        let result = resolve_redirect(&entries, "/viejo-post/", None);
        let resolved = result.expect("global exact redirect should match");
        assert_eq!(resolved.to_path, "/blog/nuevo-post/");
        assert_eq!(resolved.status_code, 301);
        assert_eq!(resolved.redirect_id, "r1");
    }

    #[test]
    fn resolve_series_specific_takes_priority_over_global() {
        let entries = vec![
            make_entry("g1", "/episodio/1/", "/blog/primero/", 301, None, None),
            make_entry(
                "s1",
                "/episodio/1/",
                "/podcast/atareao/episodio/1/",
                301,
                Some(1),
                None,
            ),
        ];

        let resolved = resolve_redirect(&entries, "/episodio/1/", Some(1))
            .expect("series-specific redirect should match");
        assert_eq!(resolved.redirect_id, "s1");
        assert_eq!(resolved.to_path, "/podcast/atareao/episodio/1/");
    }

    #[test]
    fn resolve_non_matching_path_returns_none() {
        let entries = vec![make_entry(
            "g1",
            "/viejo-post/",
            "/blog/nuevo-post/",
            301,
            None,
            None,
        )];

        assert!(resolve_redirect(&entries, "/inexistente/", None).is_none());
    }

    #[test]
    fn resolve_pattern_substitutes_number_token() {
        let entries = vec![make_entry(
            "s1",
            "/podcast/atareao/episodio/{number}/",
            "/podcast/atareao/episodio/{number}/",
            301,
            Some(1),
            Some("episodio/{number}"),
        )];

        let resolved = resolve_redirect(&entries, "/podcast/atareao/episodio/42/", Some(1))
            .expect("pattern with {number} should match");
        assert_eq!(resolved.to_path, "/podcast/atareao/episodio/42/");
        assert_eq!(resolved.status_code, 301);
    }

    #[test]
    fn resolve_pattern_substitutes_slug_token() {
        let entries = vec![make_entry(
            "s1",
            "/podcast/atareao/episodio/{slug}/",
            "/blog/{slug}/",
            301,
            Some(1),
            Some("episodio/{slug}"),
        )];

        let resolved = resolve_redirect(
            &entries,
            "/podcast/atareao/episodio/episodio-42-docker/",
            Some(1),
        )
        .expect("pattern with {slug} should match and substitute");
        assert_eq!(resolved.to_path, "/blog/episodio-42-docker/");
    }

    #[test]
    fn resolve_pattern_substitutes_number_and_season_tokens() {
        let entries = vec![make_entry(
            "s1",
            "/tutorial/docker/temporada/{season}/episodio/{number}/",
            "/tutorial/docker/temporada/{season}/episodio/{number}/",
            302,
            Some(2),
            Some("temporada/{season}/episodio/{number}"),
        )];

        let resolved = resolve_redirect(
            &entries,
            "/tutorial/docker/temporada/1/episodio/3/",
            Some(2),
        )
        .expect("pattern with {season} and {number} should match");
        assert_eq!(resolved.to_path, "/tutorial/docker/temporada/1/episodio/3/");
        assert_eq!(resolved.status_code, 302);
    }

    #[test]
    fn resolve_pattern_series_specific_beats_global_pattern() {
        let entries = vec![
            make_entry(
                "g1",
                "/episodio/{number}/",
                "/blog/global-{number}/",
                301,
                None,
                Some("episodio/{number}"),
            ),
            make_entry(
                "s1",
                "/podcast/atareao/episodio/{number}/",
                "/podcast/atareao/episodio/{number}-ok/",
                301,
                Some(1),
                Some("episodio/{number}"),
            ),
        ];

        let resolved = resolve_redirect(&entries, "/podcast/atareao/episodio/7/", Some(1))
            .expect("series-specific pattern should match");
        assert_eq!(resolved.redirect_id, "s1");
        assert_eq!(resolved.to_path, "/podcast/atareao/episodio/7-ok/");
    }

    #[test]
    fn resolve_redirect_number_to_slug_pattern_returns_none_in_pure_resolver() {
        // number is captured, but to_path needs {slug} which requires DB lookup.
        let entries = vec![make_entry(
            "s1",
            "/podcast/atareao/episodio/{number}/",
            "/blog/{slug}/",
            301,
            Some(1),
            Some("episodio/{number}"),
        )];

        let resolved = resolve_redirect(&entries, "/podcast/atareao/episodio/42/", Some(1));
        assert!(
            resolved.is_none(),
            "pure resolver must not return a target with unresolved placeholders"
        );
    }

    #[test]
    fn resolve_pattern_falls_back_to_exact_from_path_when_pattern_does_not_match() {
        let entries = vec![make_entry(
            "s1",
            "/podcast/atareao/episodio/especial/",
            "/podcast/atareao/episodio/especial-ok/",
            301,
            Some(1),
            Some("episodio/{number}"),
        )];

        let resolved = resolve_redirect(&entries, "/podcast/atareao/episodio/especial/", Some(1))
            .expect("exact from_path fallback should match when pattern does not");
        assert_eq!(resolved.redirect_id, "s1");
        assert_eq!(resolved.to_path, "/podcast/atareao/episodio/especial-ok/");
    }
}
