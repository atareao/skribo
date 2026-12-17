# Spec Delta: Comments + Mastodon Federation

## Contracts

### Comment Model
```rust
pub struct Comment {
    pub id: i64,
    pub episode_id: i64,              // FK episodes, CASCADE
    pub parent_id: Option<i64>,       // FK comments, CASCADE (threading)
    pub author_name: String,
    pub author_email: Option<String>,
    pub author_url: Option<String>,
    pub content_md: String,
    pub content_html: String,         // Sanitized via ammonia
    pub status: CommentStatus,        // Pending | Approved | Spam
    pub mastodon_url: Option<String>, // Original ActivityPub URL if federated
    pub mastodon_account: Option<String>, // @user@instance
    pub ip_hash: Option<String>,      // SHA256(ip + salt) for rate-limit
    pub user_agent: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub enum CommentStatus { Pending, Approved, Spam }
```

### Repository Methods
```rust
pub trait CommentRepo {
    async fn list(&self, filter: CommentFilter) -> Paginated<Comment>;
    async fn get_thread(&self, episode_id: i64) -> Vec<CommentThread>; // Nested
    async fn create(&self, comment: NewComment) -> Comment;
    async fn update_status(&self, id: i64, status: CommentStatus) -> Comment;
    async fn reply(&self, parent_id: i64, reply: NewComment) -> Comment;
    async fn delete(&self, id: i64) -> bool;
    async fn count_pending(&self) -> u64;
    async fn create_from_activitypub(&self, activity: ActivityPubNote) -> Comment;
}

pub struct CommentFilter {
    pub episode_id: Option<i64>,
    pub status: Option<CommentStatus>,
    pub page: u32,
    pub per_page: u32,
}

pub struct CommentThread {
    pub comment: Comment,
    pub replies: Vec<CommentThread>,
}
```

### Events
```rust
pub enum Event {
    CommentCreated { episode_id: i64, comment_id: i64 },
    CommentApproved { episode_id: i64, comment_id: i64 },
    // ...
}

// Handler registrado en event bus:
async fn federate_comment_to_mastodon(event: Event) {
    if let Event::CommentApproved { episode_id, comment_id } = event {
        let comment = comment_repo.get(comment_id).await?;
        let episode = episode_repo.get(episode_id).await?;
        let series = series_repo.get(episode.series_id).await?;
        // Solo federar si series.type == Podcast o Show (configurable)
        if settings.mastodon_access_token.is_some() {
            let note = build_activitypub_note(&comment, &episode, &series);
            mastodon_client.create_status(note).await?;
        }
    }
}
```

### ActivityPub Inbox Handler
```rust
// POST /inbox (existing Mastodon inbox endpoint)
pub async fn handle_inbox(
    State(repos): State<Repos>,
    Json(activity): Json<ActivityPubActivity>,
) -> Result<StatusCode, InboxError> {
    match activity {
        ActivityPubActivity::Create(Create { object: Object::Note(note) }) => {
            // Verificar firma HTTP (existing)
            // Extraer: inReplyTo → episode_id, content → comment
            comment_repo.create_from_activitypub(note).await?;
            Ok(StatusCode::OK)
        }
        ActivityPubActivity::Announce(Announce { object: Object::Note(note) }) => {
            // Boost de comentario → ignorar o registrar
            Ok(StatusCode::OK)
        }
        _ => Ok(StatusCode::ACCEPTED), // Acknowledge other activities
    }
}
```

## Scenarios (BDD)

### Scenario: Local comment submitted on episode
**Given** published episode with comments enabled
**When** user submits comment form (name, email, content_md)
**Then** comment created with `status=Pending`
**And** `content_html` sanitized (no scripts, safe HTML)
**And** `ip_hash` stored for rate-limiting
**And** admin dashboard shows +1 pending

### Scenario: Admin approves comment → federates to Mastodon
**Given** pending comment on podcast episode
**And** `settings.mastodon_access_token` configured
**And** series allows federation
**When** admin clicks "Aprobar" in CommentsDashboard
**Then** comment `status=Approved`
**And** `Event::CommentApproved` emitted
**And** Mastodon `Create/Note` sent with:
  - `content` = comment.content_html (truncated + link)
  - `inReplyTo` = episode canonical URL
  - `tag` = [Mention(author@instance) if author_email known]

### Scenario: Mastodon reply received via inbox
**Given** Mastodon user replies to federated comment
**When** `POST /inbox` receives `Create/Note` with `inReplyTo` = episode URL
**And** signature verified
**Then** comment created with:
  - `status=Approved` (federated = auto-approved)
  - `mastodon_url` = note.id
  - `mastodon_account` = actor.preferredUsername + "@" + actor.domain
  - `content_html` = sanitized note.content
  - `parent_id` = local comment ID if inReplyTo matches

### Scenario: Comment thread displays correctly
**Given** episode with 3 top-level comments, one has 2 replies
**When** rendering episode detail (public)
**Then** only `Approved` comments shown
**And** threaded: parent → indented replies
**And** each shows author_name, avatar (gravatar from email), content_html, relative time
**And** "Responder" link opens form at that level

### Scenario: Admin spam action removes from public view
**Given** approved comment (local or federated)
**When** admin clicks "Spam"
**Then** comment `status=Spam`
**And** hidden from public episode detail
**And** `Event::CommentSpam` emitted (for future: report to Mastodon)

### Scenario: Rate-limit by IP hash
**Given** 10 comments from same IP in 1 hour
**When** 11th comment submitted
**Then** 429 Too Many Requests
**And** comment not created

### Scenario: Series intro allows comments (virtual episode 0)
**Given** series with `allow_comments_on_intro=true`
**When** rendering series detail (`/blog/`)
**Then** comment form appears after `intro_content_html`
**And** submitted comments use `episode_id` of virtual episode 0 (handled in repo)
**And` admin sees them in CommentsDashboard filtered by series
