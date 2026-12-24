use std::range::Range;

#[derive(Debug, PartialEq, Eq, Clone, Copy, Default)]
pub(crate) struct SrcSpan {
    location: Range<usize>,
}

impl SrcSpan {
    pub fn new(start: usize, end: usize) -> Self {
        (start..end).into()
    }

    pub fn lexeme<'src>(&self, source: &'src str) -> &'src str {
        &source[self.location]
    }

    pub fn merge(&self, other: &Self) -> Self {
        let start = self.location.start.min(other.location.start);
        let end = self.location.end.max(other.location.end);
        Self::new(start, end)
    }

    pub fn start(&self) -> usize {
        self.location.start
    }

    pub fn end(&self) -> usize {
        self.location.end
    }

    pub fn range(&self) -> Range<usize> {
        self.location
    }
}

impl From<Range<usize>> for SrcSpan {
    fn from(value: Range<usize>) -> Self {
        Self { location: value }
    }
}

impl From<std::ops::Range<usize>> for SrcSpan {
    fn from(value: std::ops::Range<usize>) -> Self {
        Self {
            location: Range::from(value),
        }
    }
}

impl From<usize> for SrcSpan {
    fn from(value: usize) -> Self {
        Self {
            location: Range {
                start: value,
                end: value + 1,
            },
        }
    }
}
