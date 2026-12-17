//! Domain models for the series-episodes refactor.
//! Re-exports the new model types aligned with the OpenSpec.

#![allow(dead_code, unused_imports)]

pub mod comment;
pub mod episode;
pub mod meta;
pub mod page;
pub mod pagination;
pub mod series;

/// Re-export Comment types from the new canonical location
pub use comment::{Comment, CommentStatus, CommentThread};
/// Re-export Episode from the new canonical location
pub use episode::Episode;
/// Re-export EpisodeStatus from the new canonical location
pub use episode::EpisodeStatus;
/// Re-export meta types
pub use meta::{AudioMeta, EpisodeMeta, SoftwareMeta, TocEntry, VideoMeta};
/// Re-export Page from the new canonical location
pub use page::{Page, PageStatus};
/// Generic pagination container.
pub use pagination::Paginated;
/// Re-export Series from the new canonical location
pub use series::Series;
/// Re-export SeriesStatus from the new canonical location
pub use series::SeriesStatus;
/// Re-export SeriesType from the new canonical location
pub use series::SeriesType;
