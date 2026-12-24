// SPDX-License-Identifier: Apache-2.0
//! Fetches rounds from the GSPro portal when the player asks for it.
//!
//! The portal's terms prohibit scripts and automated collection, so the app keeps this off until
//! the player has read that and agreed. Requests go one at a time with a pause between them, only
//! for rounds that are not stored, and any refusal ends the sync.

mod client;
mod parse;
mod vault;

pub use client::{Client, Session};
pub use parse::Round;
pub use vault::{forget_session, load_session, save_session};

use birdiebeat_core::{RoundScore, Shot};
use chrono::{DateTime, Duration, Utc};

/// Longest break taken when the portal asks for one, in minutes.
pub const MAX_BREAK: i64 = 24 * 60;

/// Shortest time between two syncs.
pub const MIN_MINUTES_BETWEEN: i64 = 15;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SyncError {
    #[error("The portal did not accept that email and password.")]
    WrongPassword,
    #[error(
        "This account asks for a second sign-in step, which BirdieBeat does not support. File import still works."
    )]
    SecondFactor,
    #[error("You are signed out of the portal. Sign in again to sync.")]
    SignedOut,
    #[error("The portal asked BirdieBeat to slow down. Try again in {0} minutes.")]
    SlowDown(i64),
    #[error("The portal refused the request (code {0}), so the sync stopped.")]
    Refused(u16),
    #[error("The portal is not available right now. Try again later.")]
    Unavailable,
    #[error("No connection to the portal. Check your internet connection.")]
    Offline,
    #[error("The portal answered in a form BirdieBeat does not know. It may have changed. File import still works.")]
    Unexpected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub shots: Vec<Shot>,
    pub scores: Vec<RoundScore>,
    pub fetched: usize,
    /// Set when the sync ended early. What arrived before that is still returned.
    pub stopped: Option<SyncError>,
}

/// Minutes to wait before another sync is allowed. `not_before` is a break the portal asked for.
pub fn wait_minutes(last: Option<DateTime<Utc>>, not_before: Option<DateTime<Utc>>, now: DateTime<Utc>) -> i64 {
    let minutes = |until: DateTime<Utc>, most: i64| (((until - now).num_seconds() + 59) / 60).clamp(0, most);
    // The upper limits keep a clock that was set back from blocking syncing for good.
    let usual = last.map_or(0, |l| minutes(l + Duration::minutes(MIN_MINUTES_BETWEEN), MIN_MINUTES_BETWEEN));
    let asked = not_before.map_or(0, |t| minutes(t, MAX_BREAK));
    usual.max(asked)
}

/// Fetches the round list, then the shots of each round that `have` does not know.
pub fn run(
    client: &Client,
    session: &Session,
    have: impl Fn(&Round) -> bool,
    mut progress: impl FnMut(Progress),
) -> Result<Outcome, SyncError> {
    let rounds = client.rounds(session)?;
    let missing: Vec<&Round> = rounds.iter().filter(|r| !have(r)).collect();
    let total = missing.len();
    let mut outcome = Outcome {
        // The list already carries the scores, so rounds that came from a file gain theirs too.
        scores: rounds.iter().filter(|r| have(r)).map(|r| r.score.clone()).collect(),
        ..Default::default()
    };
    progress(Progress { done: 0, total });
    for (i, round) in missing.into_iter().enumerate() {
        client.rest();
        match client.shots(session, round) {
            Ok(shots) => {
                outcome.shots.extend(shots);
                outcome.scores.push(round.score.clone());
                outcome.fetched += 1;
            }
            Err(e) => {
                outcome.stopped = Some(e);
                break;
            }
        }
        progress(Progress { done: i + 1, total });
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifteen_minutes_must_pass_between_syncs() {
        let now = Utc::now();
        let ago = |m| Some(now - Duration::minutes(m));
        assert_eq!(wait_minutes(None, None, now), 0);
        assert_eq!(wait_minutes(ago(0), None, now), 15);
        assert_eq!(wait_minutes(ago(14), None, now), 1);
        assert_eq!(wait_minutes(ago(15), None, now), 0);
        assert_eq!(wait_minutes(ago(-600), None, now), 15);
        // A longer break that the portal asked for is kept in full.
        assert_eq!(wait_minutes(ago(1), ago(-120), now), 120);
        assert_eq!(wait_minutes(ago(16), ago(1), now), 0);
    }
}
