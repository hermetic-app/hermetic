use std::collections::VecDeque;

use crate::{LiveOutputBatch, LiveOutputFrame, LiveOutputPage};

pub(crate) struct LiveOutputBuffer {
    frames: VecDeque<LiveOutputFrame>,
    retained_bytes: usize,
    maximum_bytes: usize,
    latest_sequence: u64,
    stream_id: String,
    legacy_cursor: u64,
}

impl LiveOutputBuffer {
    pub fn new(maximum_bytes: usize) -> Self {
        Self {
            frames: VecDeque::new(),
            retained_bytes: 0,
            maximum_bytes,
            latest_sequence: 0,
            stream_id: uuid::Uuid::new_v4().to_string(),
            legacy_cursor: 0,
        }
    }

    pub fn append(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(16 * 1024) {
            self.latest_sequence += 1;
            self.retained_bytes += chunk.len();
            self.frames.push_back(LiveOutputFrame {
                sequence: self.latest_sequence,
                bytes: chunk.to_vec(),
            });
            while self.retained_bytes > self.maximum_bytes {
                if let Some(removed) = self.frames.pop_front() {
                    self.retained_bytes -= removed.bytes.len();
                }
            }
        }
    }

    pub fn take_legacy(&mut self) -> LiveOutputBatch {
        let first_available = self.first_available_sequence();
        let dropped = self.legacy_cursor.saturating_add(1) < first_available;
        let mut bytes = Vec::new();
        for frame in self
            .frames
            .iter()
            .filter(|frame| frame.sequence > self.legacy_cursor)
        {
            bytes.extend_from_slice(&frame.bytes);
        }
        self.legacy_cursor = self.latest_sequence;
        LiveOutputBatch {
            bytes,
            older_bytes_dropped_from_live_view: dropped,
        }
    }

    pub fn page(
        &self,
        stream_id: Option<&str>,
        after_sequence: u64,
        max_bytes: usize,
    ) -> Result<LiveOutputPage, &'static str> {
        if stream_id.is_some_and(|id| id != self.stream_id) {
            return Err("live output stream changed; refresh run state");
        }
        if after_sequence > self.latest_sequence {
            return Err("live output cursor is ahead of this stream");
        }
        let first_available_sequence = self.first_available_sequence();
        let gap = after_sequence.saturating_add(1) < first_available_sequence;
        let mut frames = Vec::new();
        let mut bytes = 0;
        for frame in self
            .frames
            .iter()
            .filter(|frame| frame.sequence > after_sequence)
        {
            if bytes + frame.bytes.len() > max_bytes {
                break;
            }
            bytes += frame.bytes.len();
            frames.push(frame.clone());
        }
        let next_sequence = frames.last().map_or(after_sequence, |frame| frame.sequence);
        Ok(LiveOutputPage {
            stream_id: self.stream_id.clone(),
            first_available_sequence,
            next_sequence,
            latest_sequence: self.latest_sequence,
            gap,
            frames,
        })
    }

    fn first_available_sequence(&self) -> u64 {
        self.frames
            .front()
            .map_or(self.latest_sequence + 1, |frame| frame.sequence)
    }
}

#[cfg(test)]
mod tests {
    use super::LiveOutputBuffer;

    #[test]
    fn clients_read_independently_and_eviction_is_explicit() {
        let mut output = LiveOutputBuffer::new(6);
        output.append(b"one");
        output.append(b"two");
        let first = output.page(None, 0, 3).unwrap();
        assert_eq!(first.frames[0].bytes, b"one");
        assert_eq!(first.next_sequence, 1);
        let second_client = output.page(None, 0, 6).unwrap();
        assert_eq!(second_client.frames.len(), 2);
        assert_eq!(second_client.latest_sequence, 2);
        let legacy = output.take_legacy();
        assert_eq!(legacy.bytes, b"onetwo");
        assert_eq!(output.take_legacy().bytes.len(), 0);
        assert_eq!(output.page(None, 0, 6).unwrap().frames.len(), 2);

        output.append(b"six");
        let resumed = output.page(Some(&first.stream_id), 0, 6).unwrap();
        assert!(resumed.gap);
        assert_eq!(resumed.first_available_sequence, 2);
        assert_eq!(resumed.latest_sequence, 3);
        assert_eq!(resumed.frames.len(), 2);
        output.append(b"tri");
        output.append(b"for");
        assert!(output.take_legacy().older_bytes_dropped_from_live_view);
        assert!(output.page(Some("other-stream"), 0, 6).is_err());
        assert!(output.page(None, 99, 6).is_err());
    }
}
