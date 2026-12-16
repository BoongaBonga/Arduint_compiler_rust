use std::collections::HashMap;

use crate::{
  compiler::token::{Token, TokenKind},
  error_handling::{ArduintErr, ErrorKind, Span},
};

pub struct ScanOutput {
  pub tokens: Vec<Token>,
  pub errors: Vec<ArduintErr>,
}

/// Scanner must live as long as source str
pub struct Scanner<'a> {
  tokens: Vec<Token>,
  definitions: HashMap<String, Vec<Token>>,
  source: &'a str,
  start: usize,
  current: usize,
  line: u32,
  col_start: u32,
  col_current: u32,
  had_error: bool,
}

impl<'a> Scanner<'a> {
  pub fn new(source: &'a str) -> Self {
    Self {
      tokens: Vec::new(),
      definitions: HashMap::new(),
      source,
      start: 0,
      current: 0,
      line: 0,
      col_start: 0,
      col_current: 0,
      had_error: false,
    }
  }

  fn is_at_end(&self) -> bool {
    self.current >= self.source.len()
  }
  fn is_before_end(&self) -> bool {
    self.current + 1 >= self.source.len()
  }

  fn advance(&mut self) -> Option<char> {
    if self.source[self.current..].starts_with("\r\n") {
      self.current += 2;
      self.line += 1;
      self.col_current = 0;
      self.col_start = 0;
      return Some('\n');
    }

    if self.source[self.current..].starts_with('\r') {
      self.current += 1;
      self.line += 1;
      self.col_current = 0;
      self.col_start = 0;
      return Some('\n');
    }

    let c = self.source[self.current..].chars().next()?;

    self.current += c.len_utf8();
    if c == '\n' {
      self.line += 1;
      self.col_current = 0;
      self.col_start = 0;
    } else {
      self.col_current += 1;
    }

    Some(c)
  }

  fn peek(&self) -> Option<char> {
    self.source[self.current..].chars().next()
  }

  fn peek_next(&self) -> Option<char> {
    let mut chars = self.source[self.current..].chars();
    chars.next()?;
    chars.next()
  }

  fn match_char(&mut self, expected: char) -> bool {
    if self.peek() == Some(expected) {
      self.advance();
      true
    } else {
      false
    }
  }

  fn current_lexeme(&self) -> &'a str {
    &self.source[self.start..self.current]
  }

  fn line_comment(&mut self) {
    // Skip '//'
    self.advance();
    self.advance();

    while !self.is_at_end() {
      match self.peek() {
        Some('\n') | Some('\r') => break,
        Some(_) => {
          self.advance();
        }
        None => break,
      }
    }
  }

  fn block_comment(&mut self) -> Result<(), ArduintErr> {
    let start_line = self.line;

    // Skip '/*'
    self.advance();
    self.advance();

    while !self.is_at_end() {
      if self.peek() == Some('*') && self.peek_next() == Some('/') {
        self.advance();
        self.advance();
        return Ok(());
      }
      self.advance();
    }

    // We reached EOF without finding closing '*/'.
    self.had_error = true;
    Err(ArduintErr::new(
      ErrorKind::Compile,
      "Unterminated block comment.",
      Some(Span::new(
        start_line,
        self.col_start,
        self.line,
        self.col_current,
      )),
    ))
  }

  fn skip_whitespace(&mut self) -> Result<(), ArduintErr> {
    while !self.is_at_end() {
      let c: char = self
        .peek()
        .expect("skip_whitespace: Peek should succeed while not at end.");

      match c {
        // Spaces, tabs
        ' ' | '\r' | '\n' | '\t' => {
          self.advance();
        }
        // Comments
        '/' => {
          let Some(n) = self.peek_next() else {
            break;
          };
          match n {
            '/' => self.line_comment(),
            '*' => self.block_comment()?,
            _ => break,
          }
        }
        _ => break,
      }
    }
    self.start = self.current;
    Ok(())
  }

  fn make_token(&mut self, kind: TokenKind) -> Token {
    Token {
      kind,
      lexeme: self.current_lexeme().to_string(),
      line: self.line,
      col: self.col_start,
      length: (self.current - self.start) as u32,
    }
  }

  fn errorToken(&mut self, message: String) -> Token {
    let length: u32 = message.len() as u32;
    Token {
      kind: TokenKind::Error,
      lexeme: message,
      line: self.line,
      col: self.col_start,
      length,
    }
  }

  /// Scans one token. Does not check whitespace or if we're already at the start of the file.
  fn scan_token(&mut self) -> Result<Token, ArduintErr> {
    self.start = self.current;
    self.col_start = self.col_current;

    if self.is_at_end() {
      return Ok(self.make_token(TokenKind::Eof));
    }

    let c: char = self
      .advance()
      .expect("Cannot call scan_token() if there is nothing to scan.");

    // Check if it's an identifier, or if it's a definition

    // Match to decide what tokenKind it is.
    match c {
      ',' => return Ok(self.make_token(TokenKind::Comma)),
      _ => {
        return Err(ArduintErr::new(
          ErrorKind::Compile,
          "Unknown character.",
          Some(Span::new(
            self.line,
            self.col_start,
            self.line,
            self.col_current,
          )),
        ));
      }
    }
  }

  pub fn scan(&mut self) -> ScanOutput {
    let mut errors: Vec<ArduintErr> = Vec::new();

    // Loop through the file, creating tokens on the go
    while !self.is_at_end() {
      if let Err(e) = self.skip_whitespace() {
        errors.push(e);
        break;
      }

      match self.scan_token() {
        Ok(token) => self.tokens.push(token),
        Err(e) => errors.push(e),
      }
    }

    ScanOutput {
      tokens: std::mem::take(&mut self.tokens),
      errors,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::Scanner;
  use crate::compiler::token::TokenKind;

  #[test]
  fn closed_block_comment_is_valid() {
    let source = "// comment\r\n/* first */\r\n";
    let mut scanner = Scanner::new(source);

    let output = scanner.scan();
    assert!(output.errors.is_empty());
    assert_eq!(output.tokens.len(), 1);
    assert!(matches!(output.tokens[0].kind, TokenKind::Eof));
  }

  #[test]
  fn unterminated_block_comment_reports_error() {
    let source = "/* unterminated";
    let mut scanner = Scanner::new(source);

    let output = scanner.scan();
    assert_eq!(output.errors.len(), 1);
    assert_eq!(output.errors[0].message, "Unterminated block comment.");
  }
}
