//! What the launcher itself logs, kept until the window shows it in Logs.
//!
//! A release build on Windows has no console, so without this a warning such
//! as "left your servers.dat alone" would reach nobody.

use std::{collections::VecDeque, sync::Mutex};

/// Lines kept while nobody takes them (the terminal commands never do).
const MAX_WAITING: usize = 500;

pub struct LogBuffer {
    lines: Mutex<VecDeque<String>>,
}

pub static LAUNCHER_LOG: LogBuffer = LogBuffer::new();

impl LogBuffer {
    pub const fn new() -> LogBuffer {
        LogBuffer { lines: Mutex::new(VecDeque::new()) }
    }

    pub fn push(&self, line: String) {
        let mut lines = self.lines.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if lines.len() == MAX_WAITING {
            lines.pop_front();
        }
        lines.push_back(line);
    }

    /// Hands over everything logged since the last call, oldest first.
    pub fn take(&self) -> Vec<String> {
        self.lines.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_wait_in_order_until_taken() {
        let buffer = LogBuffer::new();
        buffer.push("um".into());
        buffer.push("dois".into());
        assert_eq!(buffer.take(), ["um", "dois"]);
        assert!(buffer.take().is_empty());
    }

    #[test]
    fn the_oldest_lines_go_when_nobody_takes_them() {
        let buffer = LogBuffer::new();
        for number in 0..MAX_WAITING + 3 {
            buffer.push(number.to_string());
        }
        let lines = buffer.take();
        assert_eq!(lines.len(), MAX_WAITING);
        assert_eq!(lines[0], "3");
    }
}
