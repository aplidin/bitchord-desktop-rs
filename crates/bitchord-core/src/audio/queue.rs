use rand::seq::SliceRandom;
use rand::thread_rng;

use crate::models::{QueueEntry, QueueSnapshot, QueueTier, RepeatMode, Song};

pub struct QueueManager {
    entries: Vec<QueueEntry>,
    original_order: Option<Vec<QueueEntry>>,
    current_index: Option<usize>,
    shuffle: bool,
    repeat: RepeatMode,
    source_title: Option<String>,
    next_uid: u64,
}

impl QueueManager {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            original_order: None,
            current_index: None,
            shuffle: false,
            repeat: RepeatMode::Off,
            source_title: None,
            next_uid: 1,
        }
    }

    fn alloc_entry(&mut self, song: Song, tier: QueueTier) -> QueueEntry {
        let uid = self.next_uid;
        self.next_uid += 1;
        QueueEntry { uid, song, tier }
    }

    pub fn set_queue(
        &mut self,
        songs: Vec<Song>,
        start_index: usize,
        source_title: Option<String>,
        start_shuffled: bool,
    ) -> Option<Song> {
        self.entries.clear();
        self.original_order = None;
        self.source_title = source_title;

        if songs.is_empty() {
            self.current_index = None;
            return None;
        }

        let clamped = start_index.min(songs.len() - 1);
        for song in songs {
            let entry = self.alloc_entry(song, QueueTier::Source);
            self.entries.push(entry);
        }
        self.current_index = Some(clamped);

        if start_shuffled || self.shuffle {
            self.shuffle = false;
            self.set_shuffle(true);
        }

        self.current_song().cloned()
    }

    pub fn append_autoplay(&mut self, songs: Vec<Song>) {
        let existing_ids: std::collections::HashSet<String> = self
            .entries
            .iter()
            .map(|e| e.song.video_id.clone())
            .collect();

        for song in songs {
            if !existing_ids.contains(&song.video_id) {
                let entry = self.alloc_entry(song, QueueTier::AutoPlay);
                self.entries.push(entry.clone());
                if let Some(ref mut orig) = self.original_order {
                    orig.push(entry);
                }
            }
        }
    }

    pub fn play_next(&mut self, song: Song) {
        let entry = self.alloc_entry(song, QueueTier::Manual);
        match self.current_index {
            Some(idx) => {
                let insert_at = (idx + 1).min(self.entries.len());
                self.entries.insert(insert_at, entry.clone());
                if let Some(ref mut orig) = self.original_order {
                    orig.push(entry);
                }
            }
            None => {
                self.entries.push(entry);
                self.current_index = Some(0);
            }
        }
    }

    pub fn add_to_queue(&mut self, song: Song) {
        let entry = self.alloc_entry(song, QueueTier::Manual);
        self.entries.push(entry.clone());
        if let Some(ref mut orig) = self.original_order {
            orig.push(entry);
        }
        if self.current_index.is_none() {
            self.current_index = Some(0);
        }
    }

    pub fn remove(&mut self, index: usize) -> Option<Song> {
        if index >= self.entries.len() {
            return None;
        }
        let removed = self.entries.remove(index);
        if let Some(ref mut orig) = self.original_order {
            orig.retain(|e| e.uid != removed.uid);
        }
        if let Some(cur) = self.current_index {
            if self.entries.is_empty() {
                self.current_index = None;
            } else if index < cur {
                self.current_index = Some(cur - 1);
            } else if index == cur {
                self.current_index = Some(cur.min(self.entries.len() - 1));
            }
        }
        Some(removed.song)
    }

    pub fn clear_upcoming(&mut self) {
        if let Some(cur) = self.current_index {
            self.entries.truncate(cur + 1);
            if let Some(ref mut orig) = self.original_order {
                let kept_uids: std::collections::HashSet<u64> =
                    self.entries.iter().map(|e| e.uid).collect();
                orig.retain(|e| kept_uids.contains(&e.uid));
            }
        } else {
            self.entries.clear();
            self.original_order = None;
        }
    }

    pub fn jump_to(&mut self, index: usize) -> Option<Song> {
        if index < self.entries.len() {
            self.current_index = Some(index);
            return Some(self.entries[index].song.clone());
        }
        None
    }

    pub fn current_song(&self) -> Option<&Song> {
        let idx = self.current_index?;
        self.entries.get(idx).map(|e| &e.song)
    }

    pub fn peek_next_song(&self) -> Option<&Song> {
        let idx = self.current_index?;
        if self.repeat == RepeatMode::One {
            return self.entries.get(idx).map(|e| &e.song);
        }
        if idx + 1 < self.entries.len() {
            return self.entries.get(idx + 1).map(|e| &e.song);
        }
        if self.repeat == RepeatMode::All && !self.entries.is_empty() {
            return self.entries.first().map(|e| &e.song);
        }
        None
    }

    pub fn has_next(&self) -> bool {
        self.peek_next_song().is_some()
    }

    pub fn has_previous(&self) -> bool {
        match self.current_index {
            Some(idx) => idx > 0 || (self.repeat == RepeatMode::All && self.entries.len() > 1),
            None => false,
        }
    }

    pub fn advance_next(&mut self, natural_end: bool) -> Option<Song> {
        let idx = self.current_index?;
        if natural_end && self.repeat == RepeatMode::One {
            return self.entries.get(idx).map(|e| e.song.clone());
        }
        if idx + 1 < self.entries.len() {
            self.current_index = Some(idx + 1);
            return Some(self.entries[idx + 1].song.clone());
        }
        if self.repeat == RepeatMode::All && !self.entries.is_empty() {
            self.current_index = Some(0);
            return Some(self.entries[0].song.clone());
        }
        None
    }

    pub fn step_previous(&mut self) -> Option<Song> {
        let idx = self.current_index?;
        if idx > 0 {
            self.current_index = Some(idx - 1);
            return Some(self.entries[idx - 1].song.clone());
        }
        if self.repeat == RepeatMode::All && !self.entries.is_empty() {
            let last = self.entries.len() - 1;
            self.current_index = Some(last);
            return Some(self.entries[last].song.clone());
        }
        None
    }

    pub fn set_shuffle(&mut self, enabled: bool) -> bool {
        if self.shuffle == enabled {
            return self.shuffle;
        }
        self.shuffle = enabled;
        if enabled {
            self.original_order = Some(self.entries.clone());
            if let Some(cur) = self.current_index {
                if cur < self.entries.len() {
                    let current_entry = self.entries.remove(cur);
                    let mut rng = thread_rng();
                    self.entries.shuffle(&mut rng);
                    self.entries.insert(0, current_entry);
                    self.current_index = Some(0);
                }
            }
        } else if let Some(orig) = self.original_order.take() {
            let cur_uid = self
                .current_index
                .and_then(|i| self.entries.get(i))
                .map(|e| e.uid);
            self.entries = orig;
            self.current_index = cur_uid
                .and_then(|uid| self.entries.iter().position(|e| e.uid == uid))
                .or_else(|| if self.entries.is_empty() { None } else { Some(0) });
        }
        self.shuffle
    }

    pub fn toggle_shuffle(&mut self) -> bool {
        let next = !self.shuffle;
        self.set_shuffle(next)
    }

    pub fn cycle_repeat(&mut self) -> RepeatMode {
        self.repeat = self.repeat.cycle();
        self.repeat
    }

    pub fn is_shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn repeat_mode(&self) -> RepeatMode {
        self.repeat
    }

    pub fn snapshot(&self) -> QueueSnapshot {
        QueueSnapshot {
            entries: self.entries.clone(),
            current_index: self.current_index,
            shuffle: self.shuffle,
            repeat: self.repeat,
            source_title: self.source_title.clone(),
        }
    }
}

impl Default for QueueManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str) -> Song {
        Song {
            video_id: id.into(),
            title: format!("Track {id}"),
            artists: vec![],
            artist_text: "Artist".into(),
            album_name: None,
            album_browse_id: None,
            duration_secs: Some(200),
            duration_text: Some("3:20".into()),
            thumbnail_url: None,
            is_explicit: false,
            is_video: false,
        }
    }

    #[test]
    fn shuffle_preserves_current_and_restores_original_order() {
        let mut q = QueueManager::new();
        q.set_queue(vec![song("a"), song("b"), song("c"), song("d")], 1, None, false);
        assert_eq!(q.current_song().unwrap().video_id, "b");

        q.toggle_shuffle();
        assert_eq!(q.current_song().unwrap().video_id, "b");
        assert_eq!(q.snapshot().current_index, Some(0));

        q.toggle_shuffle();
        assert_eq!(q.current_song().unwrap().video_id, "b");
        let snap = q.snapshot();
        let ids: Vec<&str> = snap
            .entries
            .iter()
            .map(|e| e.song.video_id.as_str())
            .collect();
        assert_eq!(ids, vec!["a", "b", "c", "d"]);
    }

    #[test]
    fn repeat_modes_work() {
        let mut q = QueueManager::new();
        q.set_queue(vec![song("1"), song("2")], 1, None, false);
        assert!(q.advance_next(true).is_none());

        q.cycle_repeat(); // All
        assert_eq!(q.advance_next(true).unwrap().video_id, "1");

        q.cycle_repeat(); // One
        assert_eq!(q.advance_next(true).unwrap().video_id, "1");
        assert_eq!(q.advance_next(false).unwrap().video_id, "2");
    }
}
