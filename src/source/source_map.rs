use crate::source::{SourceFile, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FileId(u32);
impl FileId {
    pub const UNKNOWN: FileId = FileId(u32::MAX);

    pub(crate) fn new(idx: usize) -> Self {
        FileId(idx as u32)
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }
}


#[derive(Debug, Default)]
pub struct SourceMap {
    files: Vec<SourceFile>,
}
impl SourceMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_file(&mut self, name: impl Into<String>, text: impl Into<String>) -> FileId {
        let id = FileId::new(self.files.len());

        self.files.push(SourceFile::new(id, name.into(), text.into()));

        id
    }

    pub fn get_file(&self, idx: FileId) -> &SourceFile {
        &self.files[idx.0 as usize]
    }
    
    pub fn is_multiline(&self, sp: Span) -> bool {
        let f = self.get_file(sp.file);
        f.lookup_line(sp.lo) != f.lookup_line(sp.hi)
    }

    pub fn get_lines(&self, sp: Span) -> Option<(usize, usize)> {
        let f = self.get_file(sp.file);
        Some((f.lookup_line(sp.lo)?, f.lookup_line(sp.hi)?))
    }
}
impl std::ops::Index<FileId> for SourceMap {
    type Output = SourceFile;

    fn index(&self, index: FileId) -> &Self::Output {
        &self.files[index.0 as usize]
    }
}

