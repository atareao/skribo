//! Dominio de contenidos: tipos, validación y CRUD de posts.

pub mod db;
pub mod models;

pub use db::{
    create_post, delete_post, get_post_by_id, list_posts, search_posts, update_post, ListPostsQuery,
};
#[allow(unused_imports)]
pub use models::{NewPost, Post, PostStatus, PostType, SearchHit, SearchPostsQuery, Visibility};
