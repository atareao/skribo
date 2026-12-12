//! Dominio de contenidos: tipos, validación y CRUD de posts.

pub mod db;
pub mod models;

#[allow(unused_imports)]
pub use db::{
    create_post, delete_post, get_admin_post, get_podcast_meta, get_post_by_id, get_software_meta,
    get_term_slugs, list_posts, search_posts, update_post, ListPostsQuery,
};
#[allow(unused_imports)]
pub use models::{
    AdminPostResponse, NewPost, PodcastMeta, Post, PostStatus, PostType, SearchHit,
    SearchPostsQuery, SoftwareMeta, Visibility,
};
