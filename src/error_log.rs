//! Bounded, in-memory diagnostics for the current application session.
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub struct ErrorEntry {
    pub id: u64,
    pub timestamp: u64,
    pub summary: String,
    pub details: String,
    pub expanded: bool,
}

impl ErrorEntry {
    pub fn new(id: u64, details: String) -> Self {
        let reason = details
            .lines()
            .find(|line| line.contains("ERROR:"))
            .or_else(|| details.lines().find(|line| !line.trim().is_empty()))
            .unwrap_or("Error")
            .trim();
        let summary: String = reason.chars().take(240).collect();
        Self {
            id,
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            summary,
            details,
            expanded: false,
        }
    }

    pub fn time_label(&self) -> String {
        let seconds = self.timestamp % 86400;
        format!(
            "{:02}:{:02}:{:02} UTC",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    }

    pub fn copy_text(&self) -> String {
        format!(
            "#{} · {} · Unix {}\n{}",
            self.id,
            self.time_label(),
            self.timestamp,
            self.details
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_downloader_reason_and_retains_complete_diagnostics_for_copy() {
        let details = "yt-dlp: WARNING: retrying\nERROR: HTTP Error 403: Forbidden\nCaused by: denied\nURL: https://youtube.com/watch?v=example";
        let entry = ErrorEntry::new(3, details.into());
        assert_eq!(entry.summary, "ERROR: HTTP Error 403: Forbidden");
        assert!(entry.copy_text().contains(details));
        assert!(entry.copy_text().starts_with("#3 · "));
        assert!(!entry.expanded);
        let entry = ErrorEntry::new(4, format!("\n{}", "Ошибка".repeat(100)));
        assert_eq!(entry.summary.chars().count(), 240);
        assert_eq!(entry.details.chars().count(), 601);
    }
}
