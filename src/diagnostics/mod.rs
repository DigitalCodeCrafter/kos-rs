use std::fmt::Display;

use crate::source::Span;

mod render;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ErrorGuaranteed(());

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Hint,
    Note,
    Warning,
    Error,
    Fatal,
    Bug,
}
impl Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(match self {
            Severity::Hint      => "hint",
            Severity::Note      => "note",
            Severity::Warning   => "warning",
            Severity::Error     => "error",
            Severity::Fatal     => "fatal error",
            Severity::Bug       => "internal compiler error",
        }, f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    // pub span: Option<Span>,
    pub message: String,
    pub labels: Vec<Label>,
    pub notes: Vec<String>,
    pub help: Vec<String>,
}
impl Diagnostic {
    pub fn new(severity: Severity, msg: impl Display) -> Self {
        Self {
            severity,
            // span: None,
            message: msg.to_string(),
            labels: Vec::new(),
            notes: Vec::new(),
            help: Vec::new(),
        }
    }

    // pub fn set_span(&mut self, span: Span) {
    //     self.span = Some(span);
    // }

    // pub fn with_span(mut self, span: Span) -> Self {
    //     self.span = Some(span);
    //     self
    // }

    pub fn set_note(&mut self, note: impl Display) {
        self.notes = vec![note.to_string()];
    }

    pub fn add_note(&mut self, note: impl Display) {
        self.notes.push(note.to_string());
    }

    pub fn with_note(mut self, note: impl Display) -> Self {
        self.add_note(note);
        self
    }

    pub fn set_help(&mut self, help: impl Display) {
        self.help = vec![help.to_string()];
    }

    pub fn add_help(&mut self, help: impl Display) {
        self.help.push(help.to_string());
    }

    pub fn with_help(mut self, help: impl Display) -> Self {
        self.add_help(help);
        self
    }

    pub fn add_label(&mut self, label: Label) {
        self.labels.push(label);
    }

    pub fn with_label(mut self, label: Label) -> Self {
        self.add_label(label);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelStyle {
    Primary,
    Secondary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub style: LabelStyle,
    pub span: Span,
    pub msg: Option<String>,
}
impl Label {
    pub fn new(style: LabelStyle, span: Span) -> Self {
        Label { style, span, msg: None }
    }

    pub fn primary(span: Span) -> Self {
        Self::new(LabelStyle::Primary, span)
    }

    pub fn secondary(span: Span) -> Self {
        Self::new(LabelStyle::Secondary, span)
    }

    pub fn set_message(&mut self, msg: impl Display) {
        self.msg = Some(msg.to_string());
    }

    pub fn with_message(mut self, msg: impl Display) -> Self {
        self.msg = Some(msg.to_string());
        self
    }
    
    pub fn is_primary(&self) -> bool {
        self.style == LabelStyle::Primary
    }
    
    pub fn has_message(&self) -> bool {
        self.msg.is_some()
    }
}

