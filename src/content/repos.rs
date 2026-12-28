//! Series y Episode repositorios.
//! Re-exports públicos para acceso via `skribo::content::repos`.

#![allow(unused_imports, dead_code)]

pub use crate::models::Paginated;

// Series repo functions - using actual function names from series_repo.rs
pub use crate::content::series_repo::{
    archive as archive_series, create as create_series, get_by_id as get_by_id_series,
    get_by_slug as get_by_slug_series, list as list_series, list_by_type as list_by_type_series,
    normalize_series_slug, reorder as reorder_series, update as update_series, NewSeries,
};

// Episode repo functions - using actual function names from episode_repo.rs
pub use crate::content::episode_repo::{
    create as create_episode, delete as delete_episode, get_by_id as get_by_id_episode,
    get_by_number as get_by_number_episode, get_by_slug as get_by_slug_episode,
    list_by_series as list_by_series_episode, list_pages_without_series,
    next_number as next_number_episode, publish as publish_episode,
    search_fts as search_fts_episode, update as update_episode, EpisodeWithSeries, NewEpisode,
};

// Page repo functions
pub use crate::content::page_repo::{
    create as create_page, delete as delete_page, get_by_id as get_by_id_page,
    get_by_slug as get_by_slug_page, list as list_page, publish as publish_page,
    update as update_page, NewPage,
};

// Comment repo functions
pub use crate::content::comment_repo::{
    approve as approve_comment, count_pending as count_pending_comments,
    count_recent_by_ip as count_recent_by_ip_comment, create as create_comment,
    create_from_activitypub as create_comment_from_activitypub, delete as delete_comment,
    get_by_id as get_by_id_comment, get_thread as get_thread_comment, list as list_comments,
    list_by_episode as list_by_episode_comment, reply as reply_comment,
    set_status as set_status_comment, CommentFilter, NewComment,
};

// Redirect repo functions (new series/episode-aware redirect table)
pub use crate::content::redirect_repo::{
    create as create_redirect_entry, delete as delete_redirect_entry,
    get_by_id as get_by_id_redirect_entry, list as list_redirect_entries, list_paginated,
    record_hit, resolve_redirect, resolve_redirect_with_db, update as update_redirect_entry,
    NewRedirectEntry, RedirectEntry, ResolvedRedirect,
};
