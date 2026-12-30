use std::collections::VecDeque;

const MAX_KEPT_TEXTS: usize = 16;

/// The server has one composing state for all clients. This keeps track of the
/// client it belongs to, and gives no other client its text.
#[derive(Debug, Default)]
pub struct CompositionOwner {
    client: u64,
    /// Texts finished for clients that have not asked for them yet, oldest first.
    kept: VecDeque<(u64, String)>,
}

impl CompositionOwner {
    /// Whether the composition belongs to this client.
    pub fn is(&self, client: u64) -> bool {
        self.client == client
    }

    /// `finished` is the text of the composition that the previous owner had.
    pub fn hand_over(&mut self, client: u64, finished: &str) {
        if !finished.is_empty() {
            self.kept.push_back((self.client, finished.to_owned()));
            if self.kept.len() > MAX_KEPT_TEXTS {
                self.kept.pop_front();
            }
        }
        self.client = client;
    }

    /// Removes and returns the oldest text kept for the client.
    pub fn take_text(&mut self, client: u64) -> String {
        self.kept
            .iter()
            .position(|(owner, _)| *owner == client)
            .and_then(|index| self.kept.remove(index))
            .map(|(_, text)| text)
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "composition_owner_tests.rs"]
mod tests;
