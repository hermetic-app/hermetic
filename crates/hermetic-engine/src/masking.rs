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

#[cfg(test)]
mod tests {
    use super::StreamingMasker;

    #[test]
    fn masks_across_boundaries_without_decoding_utf8_or_controls() {
        let mut masker = StreamingMasker::new(vec![b"s\xC3\xABcret".to_vec()]);
        let mut output = masker.push(b"\x1b[31ms\xC3");
        output.extend(masker.push(b"\xABcr"));
        output.extend(masker.push(b"et\x1b[0m\xFF"));
        output.extend(masker.finish());
        assert_eq!(output, b"\x1b[31m***\x1b[0m\xFF");
    }
}
