use super::{HOUR, MINUTE, Millis, Selection};

const MARGINS: [(Millis, &str); 9] = [
    (MINUTE, "1 minute"),
    (5 * MINUTE, "5 minutes"),
    (15 * MINUTE, "15 minutes"),
    (30 * MINUTE, "30 minutes"),
    (HOUR, "1 hour"),
    (3 * HOUR, "3 hours"),
    (6 * HOUR, "6 hours"),
    (12 * HOUR, "12 hours"),
    (24 * HOUR, "24 hours"),
];

/// A stretch of time on both sides of one line, widened or narrowed in steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surroundings {
    pub at: Millis,
    step: usize,
}

impl Surroundings {
    pub fn new(at: Millis) -> Self {
        Self { at, step: 0 }
    }

    pub fn margin(self) -> &'static str {
        MARGINS[self.step].1
    }

    pub fn selection(self) -> Selection {
        Selection::around(self.at, MARGINS[self.step].0)
    }

    pub fn wider(self) -> Option<Self> {
        let step = self.step + 1;
        (step < MARGINS.len()).then_some(Self { step, ..self })
    }

    pub fn narrower(self) -> Option<Self> {
        let step = self.step.checked_sub(1)?;
        Some(Self { step, ..self })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widens_and_narrows_within_its_steps() {
        let first = Surroundings::new(10 * HOUR);
        assert_eq!(first.narrower(), None);
        assert_eq!(first.selection(), Selection::around(10 * HOUR, MINUTE));
        let next = first.wider().unwrap();
        assert_eq!(next.margin(), "5 minutes");
        assert_eq!(next.selection().from, 10 * HOUR - 5 * MINUTE);
        assert_eq!(next.narrower(), Some(first));
        let last = std::iter::successors(Some(first), |s| s.wider()).last();
        assert_eq!(last.unwrap().margin(), "24 hours");
    }

    #[test]
    fn covers_only_when_both_ends_are_reached() {
        let selection = Selection::around(100, 50);
        assert!(selection.covers(50, 150));
        assert!(!selection.covers(49, 150));
        assert!(!selection.covers(50, 151));
    }
}
