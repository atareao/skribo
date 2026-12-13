//! Dominio de contenidos: tipos, validación y CRUD de posts.

pub mod db;
pub mod models;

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
