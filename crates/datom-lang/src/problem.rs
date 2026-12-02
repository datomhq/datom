use std::fmt::Display;

use codespan_reporting::diagnostic::Diagnostic;
use codespan_reporting::diagnostic::Label as CodeSpanLabel;

use crate::{scanner::TokenKind, src_span::SrcSpan};

pub enum ProblemKind {
    UnexpectedCharacter,
    UnterminatedString,
    ExpectedToken { expected: Vec<TokenKind> },
    UnexpectedToken,
}

impl ProblemKind {
    pub fn code(&self) -> &'static str {
        match self {
            // syntax-level issues 0000-0999
            Self::UnexpectedCharacter => "D0000",
            Self::UnterminatedString => "D0001",
            // parser-level issues 1000-1999
            Self::ExpectedToken { .. } => "D1000",
            Self::UnexpectedToken => "D1001",
        }
    }

    pub fn message(&self) -> &'static str {
        match self {
            ProblemKind::UnexpectedCharacter => "unexpected character",
            ProblemKind::UnterminatedString => "unterminated string",
            ProblemKind::ExpectedToken { .. } => "expected token was not found",
            ProblemKind::UnexpectedToken => "unexpected token",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LabelLevel {
    Primary,
    Secondary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    location: SrcSpan,
    level: LabelLevel,
    message: Option<String>,
}

impl Label {
    pub fn primary(location: SrcSpan) -> Self {
        Self::new(location, LabelLevel::Primary)
    }

    pub fn secondary(location: SrcSpan) -> Self {
        Self::new(location, LabelLevel::Secondary)
    }

    pub fn with_message(self, message: impl Into<String>) -> Self {
        Self {
            message: Some(message.into()),
            ..self
        }
    }

    fn new(location: SrcSpan, level: LabelLevel) -> Self {
        Self {
            location,
            level,
            message: None,
        }
    }
}

pub enum ProblemSeverity {
    Error,
    Warn,
    Info,
}

pub struct Problem {
    kind: ProblemKind,
    severity: ProblemSeverity,
    labels: Vec<Label>,
}

impl Problem {
    pub fn unexpected_character(location: SrcSpan) -> Self {
        let label = Label::primary(location).with_message("I didn't expect to see this character");

        Self {
            kind: ProblemKind::UnexpectedCharacter,
            severity: ProblemSeverity::Error,
            labels: vec![label],
        }
    }

    pub fn unterminated_string(string_start: SrcSpan, string_end: SrcSpan) -> Self {
        let start_label =
            Label::secondary(string_start).with_message("For the string starting here");

        let end_label = Label::primary(string_end)
            .with_message("I reached the end of the file here looking for the end of the string");

        Self {
            kind: ProblemKind::UnterminatedString,
            severity: ProblemSeverity::Error,
            labels: vec![start_label, end_label],
        }
    }

    pub fn label_primary(mut self, location: SrcSpan, message: impl Into<String>) -> Self {
        let label = Label::primary(location).with_message(message.into());
        self.labels.push(label);
        self
    }

    pub fn label_secondary(mut self, location: SrcSpan, message: impl Into<String>) -> Self {
        let label = Label::secondary(location).with_message(message.into());
        self.labels.push(label);
        self
    }
}

type FileId = ();

impl From<Label> for CodeSpanLabel<FileId> {
    fn from(value: Label) -> Self {
        let label = match value.level {
            LabelLevel::Primary => CodeSpanLabel::primary((), value.location.range()),
            LabelLevel::Secondary => CodeSpanLabel::secondary((), value.location.range()),
        };

        if let Some(message) = &value.message {
            label.with_message(message)
        } else {
            label
        }
    }
}

impl From<&Problem> for Diagnostic<FileId> {
    fn from(value: &Problem) -> Self {
        let diagnostic = match value.severity {
            ProblemSeverity::Error => Diagnostic::error(),
            ProblemSeverity::Warn => Diagnostic::warning(),
            ProblemSeverity::Info => Diagnostic::note(),
        };

        let labels = value.labels.clone().into_iter().map(Label::into).collect();

        diagnostic
            .with_code(value.kind.code())
            .with_message(value.kind.message())
            .with_labels(labels)
    }
}

impl Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use codespan_reporting::files::SimpleFile;
        use codespan_reporting::term::{Config, emit_into_string};

        let diagnostic: Diagnostic<FileId> = self.to_owned().into();
        let files = SimpleFile::new("test.datom", "");

        let display = emit_into_string(&Config::default(), &files, &diagnostic)
            .map_err(|_| std::fmt::Error)?;

        write!(f, "{display}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_a_problem() {
        let location = SrcSpan::new(0, 1);
        let problem = Problem::unexpected_character(location);
        eprintln!("{problem}");
        panic!("testing");
    }
}
