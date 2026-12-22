//! Handing what the user does to a remote desktop without ever waiting for it.

use tokio::sync::mpsc::Sender;

/// Queues `input`. When the connection is behind, mouse moves are dropped first: they may
/// take half of the queue, so a flood of them cannot push out the release of a key, which
/// would leave it held down on the other side.
pub(crate) fn offer<Input>(queue: &Sender<Input>, input: Input, is_mouse_move: bool) {
    if is_mouse_move && queue.capacity() <= queue.max_capacity() / 2 {
        return;
    }
    // A full queue drops the input rather than freezing the window.
    let _ = queue.try_send(input);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    #[test]
    fn a_flood_of_mouse_moves_leaves_room_for_keys() {
        let (queue, mut waiting) = mpsc::channel(8);

        for _ in 0..100 {
            offer(&queue, "move", true);
        }
        offer(&queue, "key up", false);

        let mut queued = Vec::new();
        while let Ok(input) = waiting.try_recv() {
            queued.push(input);
        }
        assert_eq!(queued, ["move", "move", "move", "move", "key up"]);
    }
}
