//! Dominio de contenidos: tipos, validación y CRUD de posts.

pub mod comment_repo;
pub mod db;
pub mod episode_repo;
pub mod models;
pub mod page_repo;
pub mod redirect_repo;
pub mod repos;
pub mod series_repo;
pub mod templates;

#[allow(unused_imports)]
pub use db::{
    create_post, create_redirect, delete_post, delete_redirect, get_admin_post, get_podcast_meta,
    get_post_by_id, get_redirect, get_software_meta, get_term_slugs, list_posts, list_redirects,
    search_posts, update_post, update_redirect, ListPostsQuery,
};
#[allow(unused_imports)]
pub use models::{
    AdminPostResponse, NewPost, NewRedirect, PodcastMeta, Post, PostStatus, PostType, Redirect,
    SearchHit, SearchPostsQuery, SoftwareMeta, Visibility,
};
#[allow(unused_imports)]
pub use templates::{
    create_custom_template, current_overrides, delete_custom_template, exists_custom_template,
    get_template_detail, list_templates, list_versions, publish_version, version_source,
    TemplateDetail, TemplateSummary, TemplateVersion,
};

// Re-exports from series_repo for convenience
#[allow(unused_imports)]
pub use crate::content::series_repo::{
    create as create_series, delete as delete_series, get_by_id as get_by_id_series,
    get_by_slug as get_by_slug_series, list as list_series, list_by_type as list_by_type_series,
    normalize_series_slug, reorder as reorder_series, update as update_series, NewSeries,
};

// Re-exports from episode_repo for convenience
#[allow(unused_imports)]
pub use crate::content::episode_repo::{
    create as create_episode, delete as delete_episode, get_by_id as get_by_id_episode,
    get_by_number as get_by_number_episode, get_by_slug as get_by_slug_episode,
    list_by_series as list_by_series_episode, next_number as next_number_episode,
    publish as publish_episode, search_fts as search_fts_episode, update as update_episode,
    EpisodeWithSeries, NewEpisode,
};

// Re-exports from page_repo for convenience
#[allow(unused_imports)]
pub use crate::content::page_repo::{
    create as create_page, delete as delete_page, get_by_id as get_by_id_page,
    get_by_slug as get_by_slug_page, list as list_page, publish as publish_page,
    update as update_page, NewPage,
};

// Re-exports from comment_repo for convenience
#[allow(unused_imports)]
pub use crate::content::comment_repo::{
    approve as approve_comment, count_pending as count_pending_comments, create as create_comment,
    create_from_activitypub as create_comment_from_activitypub, delete as delete_comment,
    get_by_id as get_by_id_comment, get_thread as get_thread_comment, list as list_comments,
    list_by_episode as list_by_episode_comment, reply as reply_comment,
    set_status as set_status_comment, CommentFilter, NewComment,
};

// Re-exports from redirect_repo for convenience
#[allow(unused_imports)]
pub use crate::content::redirect_repo::{
    create as create_redirect_entry, delete as delete_redirect_entry,
    get_by_id as get_by_id_redirect_entry, list as list_redirect_entries, resolve_redirect,
    resolve_redirect_with_db, update as update_redirect_entry, NewRedirectEntry, RedirectEntry,
    ResolvedRedirect,
};
