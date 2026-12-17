# Spec Delta: Redirects Middleware

## Contracts

### Redirect Model (Extended)
```rust
pub struct Redirect {
    pub id: i64,
    pub from_path: String,           // Original: "/old-path/"
    pub to_path: String,             // Target: "/new-path/"
    pub status_code: i16,            // 301, 302, 307, 308
    pub series_id: Option<i64>,      // NEW: FK series, SET NULL
    pub pattern: Option<String>,     // NEW: "episodio/{number}" -> "episodio/{slug}"
    pub created_at: DateTime<Utc>,
}
```

### Middleware Logic
```rust
pub async fn redirect_middleware(
    State(repos): State<Repos>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    
    // 1. Series-specific redirects (highest priority)
    if let Some(series_id) = extract_series_id_from_path(path) {
        if let Some(redirect) = repos.redirects.find_by_series_and_path(series_id, path).await? {
            return apply_redirect(redirect, path);
        }
    }
    
    // 2. Global redirects (series_id IS NULL)
    if let Some(redirect) = repos.redirects.find_global_by_path(path).await? {
        return apply_redirect(redirect, path);
    }
    
    // 3. Trailing slash normalization (301)
    if !path.ends_with('/') && !has_extension(path) && !path.starts_with("/api/") && !path.starts_with("/admin") {
        return Redirect::permanent(&format!("{}/", path));
    }
    
    // 4. Continue to next handler (404 handled later)
    next.run(request).await
}

fn apply_redirect(redirect: &Redirect, request_path: &str) -> Response {
    let to = if let Some(pattern) = &redirect.pattern {
        // Resolve placeholders: {number}, {slug}, {season}, {series_slug}
        resolve_pattern(pattern, request_path, redirect.series_id)
    } else {
        redirect.to_path.clone()
    };
    
    Redirect::with_status(to, redirect.status_code)
}
```

### Pattern Resolution
```rust
// pattern: "episodio/{number}" → to_path: "/blog/{slug}/"
// request: "/podcast/atareao/episodio/42/"
// series_id: 1 (atareao)
// 
// 1. Extract {number}=42 from request_path using pattern
// 2. Find episode in series 1 with number=42
// 3. Get episode.slug → "episodio-42-docker"
// 4. Replace {slug} in to_path → "/blog/episodio-42-docker/"
// 5. Return redirect to that URL

fn resolve_pattern(pattern: &str, request_path: &str, series_id: Option<i64>) -> String {
    // Parse pattern placeholders
    // Match against request_path to extract values
    // Query DB for dynamic values (slug from number, etc.)
    // Interpolate into to_path
}
```

## Scenarios (BDD)

### Scenario: Global redirect works (legacy)
**Given** redirect: `from="/viejo-post/"`, `to="/blog/nuevo-post/"`, `series_id=NULL`
**When** GET `/viejo-post/`
**Then** 301 Redirect to `/blog/nuevo-post/`

### Scenario: Series-specific redirect takes priority
**Given** global redirect: `from="/episodio/1/"`, `to="/blog/primero/"`
**And** series-specific redirect (series_id=1): `from="/episodio/1/"`, `to="/podcast/atareao/episodio/1/"`
**When** GET `/podcast/atareao/episodio/1/` (path matches series 1)
**Then** 301 Redirect to `/podcast/atareao/episodio/1/` (series-specific wins)

### Scenario: Pattern redirect number → slug
**Given** series "atareao" (id=1) has episode number=42, slug="episodio-42-docker"
**And** redirect: `series_id=1`, `pattern="episodio/{number}"`, `to_path="/blog/{slug}/"`, `status_code=301`
**When** GET `/podcast/atareao/episodio/42/`
**Then** 301 Redirect to `/blog/episodio-42-docker/`

### Scenario: Pattern redirect slug → number
**Given** redirect: `series_id=1`, `pattern="episodio/{slug}"`, `to_path="/podcast/atareao/episodio/{number}/"`
**When** GET `/podcast/atareao/episodio/episodio-42-docker/`
**Then** 301 Redirect to `/podcast/atareao/episodio/42/`

### Scenario: Pattern with season placeholder
**Given** redirect: `pattern="temporada/{season}/episodio/{number}"`, `to_path="/blog/{year}/{slug}/"`
**When** GET `/tutorial/docker/temporada/1/episodio/3/`
**And** episode season=1, number=3, slug="03-volumenes", published_at=2024-01-15
**Then** 301 Redirect to `/blog/2024/03-volumenes/`

### Scenario: Trailing slash normalization (before 404)
**Given** no redirect matches `/blog/post-sin-slash`
**And** no file extension, not `/api/`, not `/admin`
**When** GET `/blog/post-sin-slash`
**Then** 301 Redirect to `/blog/post-sin-slash/`

### Scenario: No redirect → 404 handler
**Given** no redirect matches `/inexistente/`
**When** GET `/inexistente/`
**Then** 404 Not Found
**And** renders `page_detail('404')` if page exists, else default 404 template

### Scenario: Redirect excludes API and admin paths
**When** GET `/api/admin/series` (no trailing slash)
**Then** NO 301 redirect (API paths excluded)
**When** GET `/admin/series` (no trailing slash)
**Then** NO 301 redirect (admin paths excluded)

### Scenario: Pattern resolution fails gracefully
**Given** redirect with pattern `episodio/{number}` but episode number=999 doesn't exist
**When** GET `/podcast/atareao/episodio/999/`
**Then** pattern resolution returns None
**And** middleware continues to next handler (404)
**And** NO redirect loop
