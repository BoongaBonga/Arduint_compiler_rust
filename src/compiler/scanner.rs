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

  fn current_lexeme_span(&self) -> Span {
    Span {
      start_line: self.line,
      start_col: self.col_start,
      end_line: self.line,
      end_col: self.col_current,
    }
  }

  /// Skips a one-line comment without consumening trailing '\n'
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
        ' ' | '\r' | '\t' => {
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
  fn make_double_token(&mut self, kind: TokenKind) -> Token {
    self.advance();
    self.make_token(kind)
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

  fn check_keyword(&self, start: usize, rest: &str, kind: TokenKind) -> TokenKind {
    let lexeme = &self.current_lexeme()[start..];
    if lexeme.len() == rest.len() && lexeme == rest {
      kind
    } else {
      TokenKind::Identifier
    }
  }

  fn identifier_type(&mut self) -> TokenKind {
    let current: &str = self.current_lexeme();
    let length: usize = current.len();
    let mut lexeme: std::str::Chars<'_> = current.chars();

    match lexeme
      .next()
      .expect("Tried getting id_type of empty identifier.")
    {
      'A' | 'a' => {
        // If it's just A, scan it like an Analog token. (it might follow an expr)
        let Some(n) = lexeme.next() else {
          return TokenKind::Analog;
        };
        // If the rest is not a number, scan it like a normal identifier
        if !n.is_ascii_digit() {
          match length {
            3 => self.check_keyword(1, "nd", TokenKind::And),
            _ => self.check_keyword(1, "s", TokenKind::As),
          }
        } else {
          // We go back to the start of the lexeme + 1 and continue scanning from there
          self.current = self.start + 1;
          self.col_current = self.col_start + 1;
          TokenKind::Analog
        }
      }

      _ => TokenKind::Identifier,
    }
  }

  fn identifier(&mut self) -> Result<Token, ArduintErr> {
    // Consume all the character/number/_'s
    while !self.is_at_end() {
      let c: char = self
        .peek()
        .expect("identifier: peek should succeed while not at end");

      if !c.is_alphanumeric() && c != '_' {
        break;
      }
      self.advance();
    }

    // Decide what to make
    let kind: TokenKind = self.identifier_type();
    Ok(self.make_token(kind))
  }

  fn number(&mut self) -> Result<Token, ArduintErr> {
    // Scan through initial digits
    let unexpected_msg = "number: peek should succeed while not at end";
    while !self.is_at_end() && self.peek().expect(unexpected_msg).is_ascii_digit() {
      self.advance();
    }
    // check for '.'
    if !self.match_char('.') {
      return Ok(self.make_token(TokenKind::Number));
    }
    // Check whether the following digits are numeric or not
    if self.is_at_end() || !self.peek().expect(unexpected_msg).is_ascii_digit() {
      return Err(ArduintErr::new(
        ErrorKind::Compile,
        "Unterminated float.",
        Some(self.current_lexeme_span()),
      ));
    }

    // Scan remaining digits
    while !self.is_at_end() && self.peek().expect(unexpected_msg).is_ascii_digit() {
      self.advance();
    }

    Ok(self.make_token(TokenKind::Number))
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

    // Check if it's a number
    if c.is_numeric() {
      return self.number();
    }

    // Check if it's an identifier, or if it's a definition
    if c.is_alphabetic() {
      return self.identifier();
    }

    // Match to decide what tokenKind it is.
    match c {
      '\n' => Ok(self.make_token(TokenKind::Newline)),
      '\\' => Ok(self.make_token(TokenKind::Backslash)),
      ',' => Ok(self.make_token(TokenKind::Comma)),
      '.' => Ok(self.make_token(TokenKind::Dot)),
      ';' => Ok(self.make_token(TokenKind::PointComma)),
      ':' => Ok(self.make_token(TokenKind::Colon)),
      '(' => Ok(self.make_token(TokenKind::LeftRoundBracket)),
      ')' => Ok(self.make_token(TokenKind::RightRoundBracket)),
      '[' => Ok(self.make_token(TokenKind::LeftSquareBracket)),
      ']' => Ok(self.make_token(TokenKind::RightSquareBracket)),
      '{' => Ok(self.make_token(TokenKind::LeftSquigglyBracket)),
      '}' => Ok(self.make_token(TokenKind::RightSquigglyBracket)),

      '+' => match self.peek() {
        Some('+') => Ok(self.make_double_token(TokenKind::PlusPlus)),
        Some('=') => Ok(self.make_double_token(TokenKind::PlusEquals)),
        _ => Ok(self.make_token(TokenKind::Plus)),
      },
      '-' => match self.peek() {
        Some('-') => Ok(self.make_double_token(TokenKind::MinusMinus)),
        Some('=') => Ok(self.make_double_token(TokenKind::MinusEquals)),
        _ => Ok(self.make_token(TokenKind::Minus)),
      },
      '*' => match self.peek() {
        Some('=') => Ok(self.make_double_token(TokenKind::StarEquals)),
        _ => Ok(self.make_token(TokenKind::Star)),
      },
      '/' => match self.peek() {
        Some('=') => Ok(self.make_double_token(TokenKind::SlashEquals)),
        _ => Ok(self.make_token(TokenKind::Slash)),
      },
      '^' => match self.peek() {
        Some('=') => Ok(self.make_double_token(TokenKind::PowerEquals)),
        _ => Ok(self.make_token(TokenKind::Power)),
      },
      '!' => match self.peek() {
        Some('=') => Ok(self.make_double_token(TokenKind::NotEquals)),
        _ => Ok(self.make_token(TokenKind::Not)),
      },
      '=' => match self.peek() {
        Some('=') => Ok(self.make_double_token(TokenKind::EqualsEquals)),
        _ => Ok(self.make_token(TokenKind::Equals)),
      },
      '<' => match self.peek() {
        Some('=') => Ok(self.make_double_token(TokenKind::LessEquals)),
        _ => Ok(self.make_token(TokenKind::Less)),
      },
      '>' => match self.peek() {
        Some('=') => Ok(self.make_double_token(TokenKind::GreaterEquals)),
        _ => Ok(self.make_token(TokenKind::Greater)),
      },
      '%' => match self.peek() {
        Some('=') => Ok(self.make_double_token(TokenKind::PercentEquals)),
        _ => Ok(self.make_token(TokenKind::Percent)),
      },
      '&' => match self.peek() {
        Some('&') => Ok(self.make_double_token(TokenKind::AndAnd)),
        Some('=') => Ok(self.make_double_token(TokenKind::AndEquals)),
        _ => Ok(self.make_token(TokenKind::And)),
      },
      '|' => match self.peek() {
        Some('|') => Ok(self.make_double_token(TokenKind::OrOr)),
        Some('=') => Ok(self.make_double_token(TokenKind::OrEquals)),
        _ => Ok(self.make_token(TokenKind::Or)),
      },
      _ => Err(ArduintErr::new(
        ErrorKind::Compile,
        "Unknown character.",
        Some(self.current_lexeme_span()),
      )),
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
  use std::assert_eq;

  use super::Scanner;
  use crate::compiler::token::{Token, TokenKind};

  #[test]
  fn number_errs() {
    let source = "123 0 0.123 0. .123 1.";
    let mut scanner = Scanner::new(source);

    let output = scanner.scan();
    assert_eq!(output.errors.len(), 2);
    assert_eq!(output.tokens[2].kind, TokenKind::Number);
  }

  #[test]
  fn analog_scanning() {
    let source = "A12, A 12, A9, A0, A1.2, A(1+3), A133";
    let mut scanner = Scanner::new(source);

    let output = scanner.scan();
    assert_eq!(
      output.tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
      vec![
        TokenKind::Analog,
        TokenKind::Number,
        TokenKind::Comma,
        TokenKind::Analog,
        TokenKind::Number,
        TokenKind::Comma,
        TokenKind::Analog,
        TokenKind::Number,
        TokenKind::Comma,
        TokenKind::Analog,
        TokenKind::Number,
        TokenKind::Comma,
        TokenKind::Analog,
        TokenKind::Number,
        TokenKind::Comma,
        TokenKind::Analog,
        TokenKind::LeftRoundBracket,
        TokenKind::Number,
        TokenKind::Plus,
        TokenKind::Number,
        TokenKind::RightRoundBracket,
        TokenKind::Comma,
        TokenKind::Analog,
        TokenKind::Number
      ]
    );
  }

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

  #[test]
  fn newline() {
    let source = ".\n\n,";
    let mut scanner = Scanner::new(source);

    let output: super::ScanOutput = scanner.scan();
    assert_eq!(output.errors.len(), 0);
    assert_eq!(output.tokens[1].kind, TokenKind::Newline);
  }

  #[test]
  fn comment_leaves_newline() {
    let source = "//comment\n,";
    let mut scanner = Scanner::new(source);

    let output: super::ScanOutput = scanner.scan();
    assert_eq!(output.errors.len(), 0);
    assert_eq!(output.tokens[0].kind, TokenKind::Newline);
  }

  #[test]
  fn block_comment_leaves_newline() {
    let source = "/*comm\nent*/\n,";
    let mut scanner = Scanner::new(source);

    let output: super::ScanOutput = scanner.scan();
    assert_eq!(output.errors.len(), 0);
    assert_eq!(output.tokens[0].kind, TokenKind::Newline);
  }

  #[test]
  fn one_and_two_char_tokens() {
    let source = "\\\\ , . ; : ( ) [ ] { } + ++ += - -- -= * *= / /= ^ ^= ! != = == < <= > >= % %= & && &= | || |=\n";
    let mut scanner = Scanner::new(source);

    let output: super::ScanOutput = scanner.scan();
    assert!(output.errors.is_empty());
    assert_eq!(
      output.tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
      vec![
        TokenKind::Backslash,
        TokenKind::Backslash,
        TokenKind::Comma,
        TokenKind::Dot,
        TokenKind::PointComma,
        TokenKind::Colon,
        TokenKind::LeftRoundBracket,
        TokenKind::RightRoundBracket,
        TokenKind::LeftSquareBracket,
        TokenKind::RightSquareBracket,
        TokenKind::LeftSquigglyBracket,
        TokenKind::RightSquigglyBracket,
        TokenKind::Plus,
        TokenKind::PlusPlus,
        TokenKind::PlusEquals,
        TokenKind::Minus,
        TokenKind::MinusMinus,
        TokenKind::MinusEquals,
        TokenKind::Star,
        TokenKind::StarEquals,
        TokenKind::Slash,
        TokenKind::SlashEquals,
        TokenKind::Power,
        TokenKind::PowerEquals,
        TokenKind::Not,
        TokenKind::NotEquals,
        TokenKind::Equals,
        TokenKind::EqualsEquals,
        TokenKind::Less,
        TokenKind::LessEquals,
        TokenKind::Greater,
        TokenKind::GreaterEquals,
        TokenKind::Percent,
        TokenKind::PercentEquals,
        TokenKind::And,
        TokenKind::AndAnd,
        TokenKind::AndEquals,
        TokenKind::Or,
        TokenKind::OrOr,
        TokenKind::OrEquals,
        TokenKind::Newline
      ]
    );
  }
}
