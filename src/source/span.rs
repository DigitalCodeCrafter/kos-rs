use crate::source::FileId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    pub file: FileId,
    pub lo: u32,
    pub hi: u32,
}
impl Span {
    pub const DUMMY: Span = Span::new(0, 0, FileId::UNKNOWN);

    pub const fn new(lo: u32, hi: u32, file: FileId) -> Self {
        assert!(lo <= hi);
        Span { lo, hi, file }
    }

    pub fn to(self, end: Self) -> Self {
        assert_eq!(self.file, end.file);
        Span {
            file: self.file,
            lo: std::cmp::min(self.lo, end.lo),
            hi: std::cmp::max(self.hi, end.hi),
        }
    }

    pub fn between(self, end: Self) -> Self {
        assert_eq!(self.file, end.file);
        Span {
            file: self.file,
            lo: std::cmp::min(self.hi, end.hi),
            hi: std::cmp::max(self.lo, end.lo),
        }
    }

    pub fn until(self, end: Self) -> Self {
        assert_eq!(self.file, end.file);
        Span {
            file: self.file,
            lo: std::cmp::min(self.lo, end.lo),
            hi: std::cmp::max(self.lo, end.lo),
        }
    }

    pub fn len(&self) -> u32 {
        self.hi - self.lo
    }

    pub fn is_empty(&self) -> bool {
        self.hi == self.lo
    }

    pub fn is_dummy(&self) -> bool {
        self == &Self::DUMMY
    }
}

