//! Generic pagination container for list/search results.

use serde::{Deserialize, Serialize};

/// Paginated result set.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Paginated<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub offset: i64,
    pub limit: i64,
}
