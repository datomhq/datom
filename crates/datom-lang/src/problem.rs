use codespan_reporting::diagnostic::Diagnostic as CodeSpanDiagnostic;
use codespan_reporting::diagnostic::Label as CodeSpanLabel;

use crate::{scanner::TokenKind, src_span::SrcSpan};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProblemKind {
    UnexpectedCharacter,
    UnterminatedString,
    ExpectedToken,
    UnexpectedToken,
    InvalidNumber,
    UndefinedVariable,
    RecursiveType,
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
            Self::InvalidNumber => "D1002",
            // typecheck-level issues 2000-2999
            Self::UndefinedVariable => "D2000",
            Self::RecursiveType => "D2001",
        }
    }

    fn message(&self) -> &'static str {
        match self {
            ProblemKind::UnexpectedCharacter => "unexpected character",
            ProblemKind::UnterminatedString => "unterminated string",
            ProblemKind::ExpectedToken => "expected token was not found",
            ProblemKind::UnexpectedToken => "unexpected token",
            ProblemKind::InvalidNumber => "invalid number literal",
            ProblemKind::UndefinedVariable => "variable has not been defined in this scope",
            ProblemKind::RecursiveType => "type references itself recursively",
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
    help: Option<String>,
}

impl Problem {
    pub(crate) fn unexpected_character(location: SrcSpan) -> Self {
        let marker =
            Marker::primary(location).with_message("I didn't expect to see this character");

        Self {
            kind: ProblemKind::UnexpectedCharacter,
            severity: ProblemSeverity::Error,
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
            kind: ProblemKind::UnterminatedString,
            severity: ProblemSeverity::Error,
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
            kind: ProblemKind::ExpectedToken,
            severity: ProblemSeverity::Error,
            markers: vec![marker],
            help: None,
        }
    }

    pub(crate) fn unexpected_token(location: SrcSpan, kind: TokenKind) -> Self {
        let marker = Marker::primary(location)
            .with_message(format!("I didn't expect to find a {kind} token here"));

        Self {
            kind: ProblemKind::UnexpectedToken,
            severity: ProblemSeverity::Error,
            markers: vec![marker],
            help: None,
        }
    }

    pub(crate) fn invalid_number(location: SrcSpan) -> Self {
        let marker = Marker::primary(location)
            .with_message("I couldn't parse this number as a floating point literal".to_string());

        Self {
            kind: ProblemKind::InvalidNumber,
            severity: ProblemSeverity::Error,
            markers: vec![marker],
            help: Some(
                "Number literals must only contain digits, decimals, and underscores".to_string(),
            ),
        }
    }

    pub(crate) fn undefined_variable(location: SrcSpan) -> Self {
        let marker = Marker::primary(location).with_message("This variable".to_string());

        Self {
            kind: ProblemKind::UndefinedVariable,
            severity: ProblemSeverity::Error,
            markers: vec![marker],
            help: None,
        }
    }

    pub(crate) fn recursive_type(location: SrcSpan) -> Self {
        let marker = Marker::secondary(location).with_message("This type".to_string());

        Self {
            kind: ProblemKind::RecursiveType,
            severity: ProblemSeverity::Error,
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
