//! Segment inventory, retention pruning, and journal size metrics.

use crate::error::JournalError;
use crate::journal::{sync_dir, Journal};
use std::fs;
use std::path::PathBuf;

/// One segment file as known to the open journal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentInfo {
    /// Sequence number of the first record the segment holds (also in its file name).
    pub first_seq: u64,
    /// Highest sequence number stored, `None` while the segment is empty.
    pub last_seq: Option<u64>,
    /// File path.
    pub path: PathBuf,
    /// Valid bytes, header included.
    pub bytes: u64,
}

/// Summary returned by [`Journal::prune_upto`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PruneReport {
    /// Number of sealed segments deleted in this call.
    pub removed_segments: usize,
    /// Total valid bytes reclaimed in this call.
    pub removed_bytes: u64,
}

/// Point-in-time inventory and cumulative pruning counters for a [`Journal`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JournalMetrics {
    /// Number of sealed (non-active) segments currently on disk.
    pub sealed_segments: usize,
    /// Valid bytes in the active segment, or `0` if no segment exists yet.
    pub active_bytes: u64,
    /// Total valid bytes across all segments currently retained.
    pub total_bytes: u64,
    /// Cumulative number of sealed segments deleted since open.
    pub pruned_segments: u64,
    /// Cumulative bytes reclaimed since open.
    pub pruned_bytes: u64,
    /// Lowest sequence number still present in the oldest retained segment.
    pub oldest_seq: Option<u64>,
    /// Next sequence number to be assigned on append.
    pub next_seq: u64,
}

impl Journal {
    /// Sealed segments that only hold records with `seq <= min_applied_upto`, oldest
    /// first. The active segment is never listed. Pass the minimum `applied_upto`
    /// over all recoverable world generations; backup protection is the caller's job.
    pub fn prunable(&self, min_applied_upto: u64) -> Vec<SegmentInfo> {
        let sealed = self.segments.len().saturating_sub(1);
        self.segments[..sealed]
            .iter()
            .take_while(|s| s.last_seq.is_some_and(|l| l <= min_applied_upto))
            .cloned()
            .collect()
    }

    /// Delete segments. They must be the oldest sealed segments, contiguous from the
    /// start, so no sequence gap appears.
    pub fn prune(&mut self, victims: &[SegmentInfo]) -> Result<(), JournalError> {
        let sealed = self.segments.len().saturating_sub(1);
        for (i, v) in victims.iter().enumerate() {
            if i >= sealed || self.segments[i] != *v {
                return Err(JournalError::NotPrunable(v.first_seq));
            }
        }
        let mut removed_count = 0usize;
        let mut removed_bytes = 0u64;
        let mut first_err = None;
        for v in victims {
            match fs::remove_file(&v.path) {
                Ok(()) => {
                    removed_count += 1;
                    removed_bytes += v.bytes;
                }
                Err(e) => {
                    first_err = Some(e);
                    break;
                }
            }
        }
        if removed_count > 0 {
            self.segments.drain(..removed_count);
            self.pruned_segments += removed_count as u64;
            self.pruned_bytes += removed_bytes;
            sync_dir(&self.jdir);
        }
        match first_err {
            Some(e) => Err(e.into()),
            None => Ok(()),
        }
    }

    /// Prune all oldest contiguous sealed segments whose records are all `<= safe_upto`.
    pub fn prune_upto(&mut self, safe_upto: u64) -> Result<PruneReport, JournalError> {
        let victims = self.prunable(safe_upto);
        if victims.is_empty() {
            return Ok(PruneReport::default());
        }
        let removed_bytes: u64 = victims.iter().map(|s| s.bytes).sum();
        let removed_segments = victims.len();
        self.prune(&victims)?;
        Ok(PruneReport {
            removed_segments,
            removed_bytes,
        })
    }

    /// Return current segment counts, byte totals, cumulative prune counters, and sequence bounds.
    pub fn metrics(&self) -> JournalMetrics {
        JournalMetrics {
            sealed_segments: self.segments.len().saturating_sub(1),
            active_bytes: self.segments.last().map_or(0, |s| s.bytes),
            total_bytes: self.segments.iter().map(|s| s.bytes).sum(),
            pruned_segments: self.pruned_segments,
            pruned_bytes: self.pruned_bytes,
            oldest_seq: self.segments.first().map(|s| s.first_seq),
            next_seq: self.next_seq(),
        }
    }
}
