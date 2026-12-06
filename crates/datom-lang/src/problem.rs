use std::fmt::Display;

use codespan_reporting::diagnostic::Diagnostic as CodeSpanDiagnostic;
use codespan_reporting::diagnostic::Label as CodeSpanLabel;

use crate::{scanner::TokenKind, src_span::SrcSpan};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProblemKind {
    UnexpectedCharacter,
    UnterminatedString,
    ExpectedToken,
    UnexpectedToken,
}

impl ProblemKind {
    fn code(&self) -> &'static str {
        match self {
            // syntax-level issues 0000-0999
            Self::UnexpectedCharacter => "D0000",
            Self::UnterminatedString => "D0001",
            // parser-level issues 1000-1999
            Self::ExpectedToken { .. } => "D1000",
            Self::UnexpectedToken => "D1001",
        }
    }

    fn message(&self) -> &'static str {
        match self {
            ProblemKind::UnexpectedCharacter => "unexpected character",
            ProblemKind::UnterminatedString => "unterminated string",
            ProblemKind::ExpectedToken => "expected token was not found",
            ProblemKind::UnexpectedToken => "unexpected token",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MarkerLevel {
    Primary,
    Secondary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Marker {
    location: SrcSpan,
    level: MarkerLevel,
    message: Option<String>,
}

impl Marker {
    fn primary(location: SrcSpan) -> Self {
        Self::new(location, MarkerLevel::Primary)
    }

    fn secondary(location: SrcSpan) -> Self {
        Self::new(location, MarkerLevel::Secondary)
    }

    fn with_message(self, message: impl Into<String>) -> Self {
        Self {
            message: Some(message.into()),
            ..self
        }
    }

    fn new(location: SrcSpan, level: MarkerLevel) -> Self {
        Self {
            location,
            level,
            message: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProblemSeverity {
    Error,
    Warn,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    kind: ProblemKind,
    severity: ProblemSeverity,
    markers: Vec<Marker>,
}

impl Problem {
    pub(crate) fn unexpected_character(location: SrcSpan) -> Self {
        let marker =
            Marker::primary(location).with_message("I didn't expect to see this character");

        Self {
            kind: ProblemKind::UnexpectedCharacter,
            severity: ProblemSeverity::Error,
            markers: vec![marker],
        }
    }

    pub(crate) fn unterminated_string(string_start: SrcSpan, string_end: SrcSpan) -> Self {
        let start_marker =
            Marker::secondary(string_start).with_message("For the string starting here");

        let end_marker = Marker::primary(string_end)
            .with_message("I reached the end of the file here looking for the end of the string");

        Self {
            kind: ProblemKind::UnterminatedString,
            severity: ProblemSeverity::Error,
            markers: vec![start_marker, end_marker],
        }
    }

    pub(crate) fn expected_token(location: SrcSpan, kind: TokenKind) -> Self {
        let marker = Marker::primary(location)
            .with_message(format!("I expected to find a {kind} token here"));

        Self {
            kind: ProblemKind::ExpectedToken,
            severity: ProblemSeverity::Error,
            markers: vec![marker],
        }
    }

    pub(crate) fn unexpected_token(location: SrcSpan, kind: TokenKind) -> Self {
        let marker = Marker::primary(location)
            .with_message(format!("I didn't expect to find a {kind} token here"));

        Self {
            kind: ProblemKind::UnexpectedToken,
            severity: ProblemSeverity::Error,
            markers: vec![marker],
        }
    }
}

pub(crate) type Result<T> = std::result::Result<T, Vec<Problem>>;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Problems(Vec<Problem>);

impl Problems {
    pub(crate) fn add(&mut self, problem: Problem) {
        self.0.push(problem);
    }

    pub(crate) fn result<T>(self, ok: T) -> Result<T> {
        if self.0.is_empty() {
            Ok(ok)
        } else {
            Err(self.0)
        }
    }
}

type FileId = ();

impl From<Marker> for CodeSpanLabel<FileId> {
    fn from(value: Marker) -> Self {
        let label = match value.level {
            MarkerLevel::Primary => CodeSpanLabel::primary((), value.location.range()),
            MarkerLevel::Secondary => CodeSpanLabel::secondary((), value.location.range()),
        };

        if let Some(message) = &value.message {
            label.with_message(message)
        } else {
            label
        }
    }
}

impl From<Problem> for CodeSpanDiagnostic<FileId> {
    fn from(value: Problem) -> Self {
        let diagnostic = match value.severity {
            ProblemSeverity::Error => CodeSpanDiagnostic::error(),
            ProblemSeverity::Warn => CodeSpanDiagnostic::warning(),
            ProblemSeverity::Info => CodeSpanDiagnostic::note(),
        };

        let labels = value.markers.into_iter().map(Marker::into).collect();

        diagnostic
            .with_code(value.kind.code())
            .with_message(value.kind.message())
            .with_labels(labels)
    }
}

impl Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use codespan_reporting::{
            files::SimpleFile,
            term::{Config, emit_into_string},
        };

        let diagnostic: CodeSpanDiagnostic<FileId> = self.to_owned().into();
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
        let location = SrcSpan::new(10, 1);
        let problem = Problem::unexpected_character(location);
        eprintln!("{problem}");
        panic!("testing");
    }
}
