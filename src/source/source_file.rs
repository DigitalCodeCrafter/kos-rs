use std::ops::Range;

use crate::source::{FileId, Span};


#[derive(Debug)]
pub struct SourceFile {
    id: FileId,
    name: String,
    text: String,
    line_starts: Vec<u32>,
}
impl SourceFile {
    pub(crate) fn new(id: FileId, name: String, text: String) -> Self {
        let mut line_starts = vec![0];

        for (offset, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push((offset + 1) as u32);
            }
        }

        SourceFile {
            id,
            name,
            text,
            line_starts,
        }
    }

    pub fn id(&self) -> FileId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn lines(&self) -> &[u32] {
        &self.line_starts
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    pub fn line_start(&self, offset: u32) -> Option<u32> {
        let line = self.lookup_line(offset)?;
        Some(self.line_starts[line])
    }

    pub fn line_bounds(&self, line: usize) -> Option<Range<u32>> {
        let start = *self.line_starts.get(line)?;
        let end = self.line_starts
            .get(line + 1)
            .copied()
            .unwrap_or(self.text.len() as u32);

        Some(start..end)
    }

    /// Gets a line from a (0-based) line index. If the line index is outside the file, `None` is returned.
    pub fn get_line(&self, line: usize) -> Option<&str> {
        let start = *self.line_starts.get(line)? as usize;

        let end = self.line_starts
            .get(line + 1)
            .map(|i| i - 1)
            .unwrap_or(self.text.len() as u32) as usize;
        
        let text = &self.text[start..end];

        Some(text)
    }

    /// lookup the (0-based) line index for a given byte offset. If the byte offset is outside the file, `None` is returned.
    pub fn lookup_line(&self, offset: u32) -> Option<usize> {
        if offset as usize > self.text.len() {
            return None;
        }

        match self.line_starts.binary_search(&offset) {
            Ok(index) => Some(index),
            Err(index) => Some(index - 1),
        }
    }

    /// lookup the (1-based) line number and (0-based) char index for a given byte offset. If the byte offset is outside the file, `None` is returned.
    pub fn lookup_file_pos(&self, offset: u32) -> Option<(usize, usize)> {
        let line = self.lookup_line(offset)?;
        let start = self.line_starts[line];
        let col = self.text[start as usize..offset as usize].chars().count();
        Some((line + 1, col))
    }

    pub fn slice(&self, span: Span) -> Option<&str> {
        if span.file != self.id {
            return None;
        }

        self.text.get(span.lo as usize..span.hi as usize)
    }
}
