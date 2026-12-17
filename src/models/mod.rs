//! Domain models for the series-episodes refactor.
//! Re-exports the new model types aligned with the OpenSpec.

#![allow(dead_code, unused_imports)]

pub mod series;
pub mod episode;
pub mod meta;
pub mod page;
pub mod comment;

/// Re-export Series from the new canonical location
pub use series::Series;
/// Re-export SeriesStatus from the new canonical location
pub use series::SeriesStatus;
/// Re-export SeriesType from the new canonical location
pub use series::SeriesType;
/// Re-export Episode from the new canonical location
pub use episode::Episode;
/// Re-export EpisodeStatus from the new canonical location
pub use episode::EpisodeStatus;
/// Re-export meta types
pub use meta::{EpisodeMeta, AudioMeta, VideoMeta, SoftwareMeta, TocEntry};
/// Re-export Page from the new canonical location
pub use page::{Page, PageStatus};
/// Re-export Comment types from the new canonical location
pub use comment::{Comment, CommentStatus, CommentThread};