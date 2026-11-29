/// Byte-oriented streaming masking. It deliberately makes no terminal-emulation claims:
/// exact known byte sequences are replaced even when split across input boundaries.
#[derive(Debug)]
pub struct StreamingMasker {
    secrets: Vec<Vec<u8>>,
    pending: Vec<u8>,
    maximum: usize,
}

impl StreamingMasker {
    #[must_use]
    pub fn new(mut secrets: Vec<Vec<u8>>) -> Self {
        secrets.retain(|secret| !secret.is_empty());
        secrets.sort_by_key(|secret| std::cmp::Reverse(secret.len()));
        secrets.dedup();
        let maximum = secrets.iter().map(Vec::len).max().unwrap_or(1);
        Self {
            secrets,
            pending: Vec::new(),
            maximum,
        }
    }

    #[must_use]
    pub fn push(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.pending.extend_from_slice(bytes);
        let safe_start_limit = self
            .pending
            .len()
            .saturating_sub(self.maximum.saturating_sub(1));
        self.take_masked(safe_start_limit)
    }

    #[must_use]
    pub fn finish(&mut self) -> Vec<u8> {
        let length = self.pending.len();
        self.take_masked(length)
    }

    fn take_masked(&mut self, start_limit: usize) -> Vec<u8> {
        let mut output = Vec::new();
        let mut consumed = 0;
        while consumed < start_limit {
            if let Some(secret) = self
                .secrets
                .iter()
                .find(|secret| self.pending[consumed..].starts_with(secret))
            {
                output.extend_from_slice(b"***");
                consumed += secret.len();
            } else {
                output.push(self.pending[consumed]);
                consumed += 1;
            }
        }
        self.pending.drain(..consumed);
        output
    }
}

#[must_use]
pub fn masked_view(chunks: &[&[u8]], secrets: Vec<Vec<u8>>) -> Vec<u8> {
    let mut masker = StreamingMasker::new(secrets);
    let mut output = Vec::new();
    for chunk in chunks {
        output.extend(masker.push(chunk));
    }
    output.extend(masker.finish());
    output
}

/// Mask a requested raw range using surrounding bytes for boundary matches.
/// `window_start` is the raw offset of `window[0]`; emitted tokens belong to
/// matches whose first raw byte lies in `[page_start, page_end)`.
#[must_use]
pub fn masked_page(
    window: &[u8],
    window_start: u64,
    page_start: u64,
    page_end: u64,
    mut secrets: Vec<Vec<u8>>,
) -> Vec<u8> {
    secrets.retain(|secret| !secret.is_empty());
    secrets.sort_by_key(|secret| std::cmp::Reverse(secret.len()));
    secrets.dedup();
    let mut output = Vec::new();
    let mut index = 0;
    while index < window.len() {
        let position = window_start + index as u64;
        if position >= page_end {
            break;
        }
        if let Some(secret) = secrets
            .iter()
            .find(|secret| window[index..].starts_with(secret))
        {
            if position >= page_start {
                output.extend_from_slice(b"***");
            }
            index += secret.len();
        } else {
            if position >= page_start {
                output.push(window[index]);
            }
            index += 1;
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{StreamingMasker, masked_page};

    #[test]
    fn masks_across_boundaries_without_decoding_utf8_or_controls() {
        let mut masker = StreamingMasker::new(vec![b"s\xC3\xABcret".to_vec()]);
        let mut output = masker.push(b"\x1b[31ms\xC3");
        output.extend(masker.push(b"\xABcr"));
        output.extend(masker.push(b"et\x1b[0m\xFF"));
        output.extend(masker.finish());
        assert_eq!(output, b"\x1b[31m***\x1b[0m\xFF");
    }

    #[test]
    fn page_boundaries_do_not_repeat_or_reveal_split_secrets() {
        let raw = b"start secret finish";
        let secrets = vec![b"secret".to_vec()];
        let first = masked_page(&raw[..12], 0, 0, 8, secrets.clone());
        let second = masked_page(&raw[3..], 3, 8, raw.len() as u64, secrets);
        assert_eq!([first, second].concat(), b"start *** finish");
    }
}
