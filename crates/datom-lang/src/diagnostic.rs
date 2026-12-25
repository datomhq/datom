use codespan_reporting::diagnostic::Diagnostic as CodeSpanDiagnostic;
use codespan_reporting::diagnostic::Label as CodeSpanLabel;

use crate::{scanner::TokenKind, src_span::SrcSpan};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiagnosticKind {
    UnexpectedCharacter,
    UnterminatedString,
    ExpectedToken,
    UnexpectedToken,
    InvalidNumber,
    UndefinedVariable,
    RecursiveType,
}

impl DiagnosticKind {
    fn code(&self) -> &'static str {
        match self {
            // syntax-level issues 0000-0999
            Self::UnexpectedCharacter => "D0000",
            Self::UnterminatedString => "D0001",
            // parser-level issues 1000-1999
            Self::ExpectedToken { .. } => "D1000",
            Self::UnexpectedToken => "D1001",
            Self::InvalidNumber => "D1002",
            // typecheck-level issues 2000-2999
            Self::UndefinedVariable => "D2000",
            Self::RecursiveType => "D2001",
        }
    }

    fn message(&self) -> &'static str {
        match self {
            DiagnosticKind::UnexpectedCharacter => "unexpected character",
            DiagnosticKind::UnterminatedString => "unterminated string",
            DiagnosticKind::ExpectedToken => "expected token was not found",
            DiagnosticKind::UnexpectedToken => "unexpected token",
            DiagnosticKind::InvalidNumber => "invalid number literal",
            DiagnosticKind::UndefinedVariable => "variable has not been defined in this scope",
            DiagnosticKind::RecursiveType => "type references itself recursively",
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
enum DiagnosticSeverity {
    Error,
    Warn,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Diagnostic {
    kind: DiagnosticKind,
    severity: DiagnosticSeverity,
    markers: Vec<Marker>,
    help: Option<String>,
}

impl Diagnostic {
    pub(crate) fn unexpected_character(location: SrcSpan) -> Self {
        let marker =
            Marker::primary(location).with_message("I didn't expect to see this character");

        Self {
            kind: DiagnosticKind::UnexpectedCharacter,
            severity: DiagnosticSeverity::Error,
            markers: vec![marker],
            help: None,
        }
    }

    pub(crate) fn unterminated_string(string_start: SrcSpan, string_end: SrcSpan) -> Self {
        let start_marker =
            Marker::secondary(string_start).with_message("For the string starting here");

        let end_marker = Marker::primary(string_end)
            .with_message("I reached the end of the file here looking for the end of the string");

        Self {
            kind: DiagnosticKind::UnterminatedString,
            severity: DiagnosticSeverity::Error,
            markers: vec![start_marker, end_marker],
            help: None,
        }
    }

    pub(crate) fn expected_token(location: SrcSpan, expected: &[TokenKind]) -> Self {
        let expected = expected
            .iter()
            .enumerate()
            .map(|(idx, kind)| {
                if idx == expected.len() - 1 {
                    format!("or '{kind}'")
                } else {
                    format!("'{kind}'")
                }
            })
            .collect::<Vec<_>>()
            .join(", ");

        let marker = Marker::primary(location)
            .with_message(format!("I expected to find one of {expected} here"));

        Self {
            kind: DiagnosticKind::ExpectedToken,
            severity: DiagnosticSeverity::Error,
            markers: vec![marker],
            help: None,
        }
    }

    pub(crate) fn unexpected_token(location: SrcSpan, kind: TokenKind) -> Self {
        let marker = Marker::primary(location)
            .with_message(format!("I didn't expect to find a {kind} token here"));

        Self {
            kind: DiagnosticKind::UnexpectedToken,
            severity: DiagnosticSeverity::Error,
            markers: vec![marker],
            help: None,
        }
    }

    pub(crate) fn invalid_number(location: SrcSpan) -> Self {
        let marker = Marker::primary(location)
            .with_message("I couldn't parse this number as a floating point literal".to_string());

        Self {
            kind: DiagnosticKind::InvalidNumber,
            severity: DiagnosticSeverity::Error,
            markers: vec![marker],
            help: Some(
                "Number literals must only contain digits, decimals, and underscores".to_string(),
            ),
        }
    }

    pub(crate) fn undefined_variable(location: SrcSpan) -> Self {
        let marker = Marker::primary(location).with_message("This variable".to_string());

        Self {
            kind: DiagnosticKind::UndefinedVariable,
            severity: DiagnosticSeverity::Error,
            markers: vec![marker],
            help: None,
        }
    }

    pub(crate) fn recursive_type(location: SrcSpan) -> Self {
        let marker = Marker::secondary(location).with_message("This type".to_string());

        Self {
            kind: DiagnosticKind::RecursiveType,
            severity: DiagnosticSeverity::Error,
            markers: vec![marker],
            help: None,
        }
    }

    pub(crate) fn render(&self, source: &str) -> String {
        use codespan_reporting::{
            files::SimpleFile,
            term::{Config, emit_into_string},
        };

        let diagnostic: CodeSpanDiagnostic<FileId> = self.to_owned().into();
        let files = SimpleFile::new("test.datom", source);

        match emit_into_string(&Config::default(), &files, &diagnostic) {
            Ok(rendered) => rendered,
            Err(_) => format!("{self:?}"),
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

impl From<Diagnostic> for CodeSpanDiagnostic<FileId> {
    fn from(value: Diagnostic) -> Self {
        let diagnostic = match value.severity {
            DiagnosticSeverity::Error => CodeSpanDiagnostic::error(),
            DiagnosticSeverity::Warn => CodeSpanDiagnostic::warning(),
            DiagnosticSeverity::Info => CodeSpanDiagnostic::note(),
        };

        let labels = value.markers.into_iter().map(Marker::into).collect();

        let diagnostic = diagnostic
            .with_code(value.kind.code())
            .with_message(value.kind.message())
            .with_labels(labels);

        if let Some(note) = value.help {
            diagnostic.with_note(note)
        } else {
            diagnostic
        }
    }
}
