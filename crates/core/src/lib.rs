// SPDX-License-Identifier: Apache-2.0
//! Everything BirdieBeat knows about golf shots, with no user interface.

pub mod achievements;
pub mod analysis;
pub mod challenges;
pub mod club;
pub mod coach;
pub mod dates;
pub mod import;
pub mod insight;
pub mod model;
pub mod number;
pub mod progress;
pub mod recap;
pub mod records;
pub mod sample;
pub mod store;

pub use analysis::Analysis;
pub use club::{Club, ClubKind};
pub use model::*;
