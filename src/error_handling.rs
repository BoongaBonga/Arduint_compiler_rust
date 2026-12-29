use std::process::ExitCode;

use tower_lsp::Client;
use tower_lsp::lsp_types::{Diagnostic, DiagnosticSeverity, Position, Range, Url};

use crate::compiler::token::Token;

#[derive(Debug, Clone, Copy)]
pub struct Span {
  pub start_line: u32,
  pub start_col: u32,
  pub end_line: u32,
  pub end_col: u32,
}

impl Span {
  pub fn new(start_line: u32, start_col: u32, end_line: u32, end_col: u32) -> Self {
    Self { start_line, start_col, end_line, end_col }
  }
}

impl From<Token> for Span {
  fn from(a: Token) -> Self {
    Self::from(&a)
  }
}
impl From<&Token> for Span {
  fn from(a: &Token) -> Self {
    Self { start_line: a.line, start_col: a.col, end_line: a.line, end_col: a.col + a.length }
  }
}

#[derive(Debug, Clone)]
pub enum ErrorKind {
  Compile,
  Vm,
  Serial,
  Cli,
}

#[derive(Debug, Clone)]
pub struct ArduintErr {
  pub kind: ErrorKind,
  pub span: Option<Span>,
  pub message: String,
}

impl ArduintErr {
  pub fn new(kind: ErrorKind, message: impl Into<String>, span: Option<Span>) -> Self {
    Self { kind, message: message.into(), span }
  }

  pub fn to_diagnostic(&self) -> Diagnostic {
    let range = self.span.as_ref().map_or_else(
      || Range::new(Position::new(0, 0), Position::new(0, 0)),
      |span| {
        Range::new(
          Position::new(span.start_line, span.start_col),
          Position::new(span.end_line, span.end_col),
        )
      },
    );

    Diagnostic {
      range,
      severity: Some(DiagnosticSeverity::ERROR),
      code: None,
      code_description: None,
      source: Some("compiler_rust".into()),
      message: format!("{:?}: {}", self.kind, self.message),
      related_information: None,
      tags: None,
      data: None,
    }
  }
}

pub enum ErrorReporter {
  Terminal,
  LanguageServer { client: Client, uri: Url },
}

impl ErrorReporter {
  pub async fn report(&self, errors: Vec<ArduintErr>) {
    match self {
      Self::Terminal => print_cli_errors(&errors),
      Self::LanguageServer { client, uri } => {
        let diagnostics = errors.iter().map(ArduintErr::to_diagnostic).collect();
        client.publish_diagnostics(uri.clone(), diagnostics, None).await;
      }
    }
  }
}

pub fn print_cli_errors(errors: &[ArduintErr]) {
  for error in errors {
    report_cli_error(error);
  }
}

pub fn report_cli_error(error: &ArduintErr) {
  match &error.span {
    Some(span) => eprintln!(
      "{:?} at ({}-{} : {}-{}):\x1b[31m [Error] {}\x1b[m",
      error.kind,
      span.start_line + 1,
      span.start_col + 1,
      span.end_line + 1,
      span.end_col + 1,
      error.message
    ),
    None => eprintln!("{:?}: \x1b[31m{}\x1b[m", error.kind, error.message),
  }
}

pub fn exit_with_error(error: &ArduintErr) -> ExitCode {
  report_cli_error(error);
  ExitCode::FAILURE
}
