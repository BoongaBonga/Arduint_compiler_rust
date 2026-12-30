use std::{collections::HashMap, print};

use crate::{
  cmd_line_flags::CMD_FLAGS,
  compiler::{
    object::{Interner, Symbol},
    token::{Token, TokenKind},
    vm::GlobalState,
  },
  error_handling::{ArduintErr, ErrorKind, Span},
};

const SAFE_PEEK_MSG: &str = "Peek should succeed while not at end.";

pub struct ScanOutput {
  pub tokens: Vec<Token>,
  pub errors: Vec<ArduintErr>,
}

/// Scanner must live as long as source str
pub struct Scanner<'a, 'b> {
  pub tokens: Vec<Token>,
  pub definitions: &'b mut HashMap<Symbol, Vec<Token>>,
  pub interner: &'b mut Interner,
  pub source: &'a str,
  start: usize,
  current: usize,
  line: u32,
  col_start: u32,
  col_current: u32,
  pub had_error: bool,
}

impl<'a, 'b> Scanner<'a, 'b> {
  pub fn new(state: &'b mut GlobalState, source: &'a str) -> Self {
    Self {
      tokens: Vec::new(),
      definitions: &mut state.definitions,
      interner: &mut state.interner,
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
  /*fn is_before_end(&self) -> bool {
    self.current + 1 >= self.source.len()
  }*/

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

    Err(ArduintErr::new(
      ErrorKind::Compile,
      "Unterminated block comment.",
      Some(Span::new(start_line, self.col_start, self.line, self.col_current)),
    ))
  }

  fn skip_whitespace(&mut self) -> Result<(), ArduintErr> {
    while !self.is_at_end() {
      let c: char = self.peek().expect(SAFE_PEEK_MSG);

      match c {
        // Spaces, tabs
        ' ' | '\t' => {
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

  /*fn error_and_skip_to_newline(&mut self, message: String) {
    let token: Token = self.error_token(message);
    self.tokens.push(token);
    while !self.is_at_end() {
      let last: char = self.advance().expect(SAFE_PEEK_MSG);
      if last == '\n' {
        break;
      }
    }
  }*/

  fn make_token(&mut self, kind: TokenKind) -> Token {
    Token {
      kind,
      lexeme: self.interner.intern(self.current_lexeme()),
      line: self.line,
      col: self.col_start,
      length: (self.current - self.start) as u32,
    }
  }
  fn make_double_token(&mut self, kind: TokenKind) -> Token {
    self.advance();
    self.make_token(kind)
  }

  /*fn error_token(&mut self, message: String) -> Token {
    let length: u32 = message.len() as u32;
    Token { kind: TokenKind::Error, lexeme: message, line: self.line, col: self.col_start, length }
  }*/

  fn define_statement(&mut self) -> Result<(), ArduintErr> {
    self.skip_whitespace()?;

    if self.is_at_end()
      || (!self.peek().expect(SAFE_PEEK_MSG).is_alphabetic()
        && '_' != self.peek().expect(SAFE_PEEK_MSG))
    {
      return Err(ArduintErr::new(
        ErrorKind::Compile,
        "Expect definition name after 'define'.",
        Some(self.current_lexeme_span()),
      ));
    }
    let name_token: Token = self.identifier()?;

    // It cannot be a reserved keyword
    if name_token.kind != TokenKind::Identifier {
      return Err(ArduintErr::new(
        ErrorKind::Compile,
        "Expect definition name after 'define'.",
        Some(Span::from(name_token)),
      ));
    }

    // Secondly, consume the 'as'
    self.skip_whitespace()?;
    if self.is_at_end() || !self.peek().expect(SAFE_PEEK_MSG).is_alphabetic() {
      return Err(ArduintErr::new(
        ErrorKind::Compile,
        "Expect 'as' after definition name.",
        Some(self.current_lexeme_span()),
      ));
    }

    let as_token: Token = self.identifier()?;
    if as_token.kind != TokenKind::As {
      return Err(ArduintErr::new(
        ErrorKind::Compile,
        "Expect 'as' after definition name.",
        Some(as_token.into()),
      ));
    }

    // Scan the actual definition
    let mut definition: Vec<Token> = Vec::new();
    loop {
      // Consume a token
      if matches!(self.peek(), Some('\n' | '\r')) {
        self.scan_token()?;
        break;
      }
      self.skip_whitespace()?;
      let token: Token = self.scan_token()?;

      // Check if it is important
      match token.kind {
        TokenKind::Newline /*| TokenKind::Eof*/ => break,
        TokenKind::Backslash => {
          // Try consuming a newline
          if self.is_at_end() {
            return Err(ArduintErr::new(
              ErrorKind::Compile,
              "Expect a newline after a '\\'.",
              Some(token.into()),
            ));
          }
          let c: char = self.advance().expect(SAFE_PEEK_MSG);
          if c == '\n' {
            continue;
          } else {
            return Err(ArduintErr::new(
              ErrorKind::Compile,
              "Expect a newline after a '\\'.",
              Some(token.into()),
            ));
          }
        }
        TokenKind::Identifier => {
          // Check if the identifier is a definition
          let local_definition: Option<&Vec<Token>> =
            self.definitions.get(&token.lexeme);
          match local_definition {
            None => (),
            Some(loc_def) => {
              // Insert the definition into this definition
              definition.extend(loc_def.iter().cloned());
              continue; // Don't insert this definition's name
            }
          }
        }
        _ => (),
      }

      // And now push the token
      definition.push(token);
    }

    // And finally don't forget to register the definition
    self.definitions.insert(name_token.lexeme, definition);

    Ok(())
  }

  fn check_keyword(&self, start: usize, rest: &str, kind: TokenKind) -> TokenKind {
    let lexeme = &self.current_lexeme()[start..];
    if lexeme.len() == rest.len() && lexeme == rest { kind } else { TokenKind::Identifier }
  }

  fn identifier_type(&mut self) -> Result<TokenKind, ArduintErr> {
    let current: &str = self.current_lexeme();
    let length: usize = current.len();
    let mut lexeme: std::str::Chars<'_> = current.chars();
    let c: char = lexeme.next().expect("Tried getting id_type of empty identifier.");

    match c {
      'A' | 'a' => {
        // If it's just A, scan it like an Analog token. (it might follow an expr)
        let Some(n) = lexeme.next() else {
          return if c == 'A' { Ok(TokenKind::Analog) } else { Ok(TokenKind::Identifier) };
        };
        // If the rest is not a number, scan it like a normal identifier
        if c == 'a' || !n.is_ascii_digit() {
          match length {
            3 => Ok(self.check_keyword(1, "nd", TokenKind::And)),
            _ => Ok(self.check_keyword(1, "s", TokenKind::As)),
          }
        } else {
          // We go back to the start of the lexeme + 1 and continue scanning from there
          self.current = self.start + 1;
          self.col_current = self.col_start + 1;
          Ok(TokenKind::Analog)
        }
      }

      'B' | 'b' => Ok(self.check_keyword(1, "reak", TokenKind::Break)),
      'C' | 'c' => {
        if length == 8 {
          Ok(self.check_keyword(1, "ontinue", TokenKind::Continue))
        } else {
          Ok(self.check_keyword(1, "ase", TokenKind::Case))
        }
      }
      'D' | 'd' => match length {
        6 => {
          let kind: TokenKind = self.check_keyword(1, "efine", TokenKind::Define);
          if kind != TokenKind::Define {
            Ok(kind)
          } else {
            self.define_statement()?;
            self.skip_whitespace()?;
            Ok(TokenKind::Newline)
          }
        }
        7 => Ok(self.check_keyword(1, "efault", TokenKind::Default)),
        5 => Ok(self.check_keyword(1, "elay", TokenKind::Delay)),
        _ => Ok(self.check_keyword(1, "o", TokenKind::Do)),
      },
      'E' | 'e' => {
        if length == 4 {
          Ok(self.check_keyword(1, "lse", TokenKind::Else))
        } else {
          Ok(self.check_keyword(1, "quals", TokenKind::EqualsEquals))
        }
      }
      'F' | 'f' => match length {
        8 => Ok(self.check_keyword(1, "unction", TokenKind::Function)),
        5 => Ok(self.check_keyword(1, "alse", TokenKind::False)),
        _ => Ok(self.check_keyword(1, "or", TokenKind::For)),
      },
      'H' | 'h' => {
        if length == 1 {
          if c == 'h' { Ok(TokenKind::Hours) } else { Ok(TokenKind::Identifier) }
        } else {
          Ok(self.check_keyword(1, "IGH", TokenKind::True))
        }
      }
      'I' | 'i' => Ok(self.check_keyword(1, "f", TokenKind::If)),
      'L' | 'l' => {
        if length == 3 {
          Ok(self.check_keyword(1, "OW", TokenKind::False))
        } else {
          Ok(self.check_keyword(1, "oop", TokenKind::Loop))
        }
      }
      'm' => match length {
        6 => Ok(self.check_keyword(1, "icros", TokenKind::Microseconds)),
        2 => Ok(self.check_keyword(1, "s", TokenKind::Milliseconds)),
        _ => Ok(self.check_keyword(1, "", TokenKind::Minutes)),
      },
      'N' | 'n' => {
        if length == 4 {
          Ok(self.check_keyword(1, "ull", TokenKind::Null))
        } else {
          Ok(self.check_keyword(1, "ot", TokenKind::Not))
        }
      }
      'O' | 'o' => Ok(self.check_keyword(1, "r", TokenKind::Or)),
      'P' | 'p' => Ok(self.check_keyword(1, "rint", TokenKind::Print)),
      'R' | 'r' => {
        if length == 7 {
          Ok(self.check_keyword(1, "eadPin", TokenKind::Readpin))
        } else {
          Ok(self.check_keyword(1, "eturn", TokenKind::Return))
        }
      }
      'S' | 's' => {
        if length == 6 {
          let n: char = lexeme.next().expect(SAFE_PEEK_MSG);
          match n {
            'e' => Ok(self.check_keyword(2, "tPin", TokenKind::Setpin)),
            _ => Ok(self.check_keyword(1, "witch", TokenKind::Switch)),
          }
        } else {
          if c == 's' { Ok(TokenKind::Seconds) } else { Ok(TokenKind::Identifier) }
        }
      }
      'T' | 't' => {
        if length == 4 {
          match lexeme.next().expect(SAFE_PEEK_MSG) {
            'r' => Ok(self.check_keyword(2, "ue", TokenKind::True)),
            _ => Ok(self.check_keyword(1, "hen", TokenKind::Then)),
          }
        } else {
          Ok(self.check_keyword(1, "o", TokenKind::To))
        }
      }
      'W' | 'w' => Ok(self.check_keyword(1, "hile", TokenKind::While)),
      'X' | 'x' => Ok(self.check_keyword(1, "or", TokenKind::Xor)),

      _ => Ok(TokenKind::Identifier),
    }
  }

  fn identifier(&mut self) -> Result<Token, ArduintErr> {
    // Consume all the character/number/_'s
    while !self.is_at_end() {
      let c: char = self.peek().expect(SAFE_PEEK_MSG);

      if !c.is_alphanumeric() && c != '_' {
        break;
      }
      self.advance();
    }

    // Decide what to make
    let kind: TokenKind = self.identifier_type()?;
    Ok(self.make_token(kind))
  }

  fn number(&mut self) -> Result<Token, ArduintErr> {
    // Scan through initial digits
    while !self.is_at_end() && self.peek().expect(SAFE_PEEK_MSG).is_ascii_digit() {
      self.advance();
    }
    // check for '.'
    if !self.match_char('.') {
      return Ok(self.make_token(TokenKind::Number));
    }
    // Check whether the following digits are numeric or not
    if self.is_at_end() || !self.peek().expect(SAFE_PEEK_MSG).is_ascii_digit() {
      return Err(ArduintErr::new(
        ErrorKind::Compile,
        "Unterminated float.",
        Some(self.current_lexeme_span()),
      ));
    }

    // Scan remaining digits
    while !self.is_at_end() && self.peek().expect(SAFE_PEEK_MSG).is_ascii_digit() {
      self.advance();
    }

    Ok(self.make_token(TokenKind::Number))
  }

  fn string(&mut self) -> Result<Token, ArduintErr> {
    let start_line: u32 = self.line;

    while !self.is_at_end() && '\"' != self.peek().expect(SAFE_PEEK_MSG) {
      self.advance();
    }
    match self.advance() {
      Some(_) => Ok(self.make_token(TokenKind::String)),
      None => Err(ArduintErr::new(
        ErrorKind::Compile,
        "Unterminated string.",
        Some(Span::new(start_line, self.col_start, self.line, self.col_current)),
      )),
    }
  }

  /// Scans one token. Does not check whitespace or if we're already at the start of the file.
  fn scan_token(&mut self) -> Result<Token, ArduintErr> {
    self.start = self.current;
    self.col_start = self.col_current;

    if self.is_at_end() {
      return Ok(self.make_token(TokenKind::Newline));
    }

    let c: char = self.advance().expect("Cannot call scan_token() if there is nothing to scan.");

    // Check if it's a number
    if c.is_numeric() {
      return self.number();
    }

    // Check if it's an identifier, or if it's a definition
    if c.is_alphabetic() || c == '_' {
      let token: Token = self.identifier()?;
      if token.kind != TokenKind::Identifier {
        return Ok(token);
      }

      // Check whether it's a definition and has been defined
      let def = self.definitions.get(&token.lexeme);
      let Some(definition) = def else {
        return Ok(token); // If not it's a regular identifier
      };
      if definition.is_empty() {
        return Ok(token);
      }

      // If it is, insert it's contents here and continue on happily
      // We stop one space before the end so as to trick the program
      // Into thinking we only scanned one token :)
      if let Some((last, rest)) = definition.split_last() {
        self.tokens.extend(rest.iter().cloned());
        return Ok(last.clone());
      }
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

      '\"' => self.string(),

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

  pub fn scan(mut self) -> ScanOutput {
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

    self.had_error = !errors.is_empty();

    let tokens: Vec<Token> = self.tokens;

    // Print output perhaps
    if CMD_FLAGS.get().expect("Should initialise flags before compilation.").debug_scanner {
      print!("\n________ Tokens ________\n");
      for token in &tokens {
        print!("[{}] ", token.print(&self.interner));
        if token.kind == TokenKind::Newline {
          print!("\n");
        }
      }
      print!("\n________________________\n");
    }

    ScanOutput { tokens, errors }
  }
}

#[cfg(test)]
mod tests {
  use std::assert_eq;

  use super::Scanner;
  use crate::{
    cmd_line_flags::{CmdFlags, CompilerMode},
    compiler::{scanner::*, token::TokenKind},
  };

  fn scan_test(source: &str) -> ScanOutput {
    let _ = CMD_FLAGS.set(CmdFlags {
      debug_parser: false,
      debug_scanner: false,
      debug_vm: false,
      lsp_mode: false,
      path: None,
      com_port: None,
      mode: CompilerMode::Lex,
    });
    let mut state: GlobalState = GlobalState::new();
    let scanner: Scanner<'_, '_> = Scanner::new(&mut state, source);
    scanner.scan()
  }
  fn make_kind_vec(tokens: Vec<Token>) -> Vec<TokenKind> {
    tokens.iter().map(|t| t.kind).collect::<Vec<_>>()
  }

  #[test]
  fn strings_and_identifiers() {
    let output: ScanOutput = scan_test("a = \"12\"; // Comment\nhello += \"world\"");
    assert!(output.errors.is_empty());
    assert_eq!(
      make_kind_vec(output.tokens),
      vec![
        TokenKind::Identifier,
        TokenKind::Equals,
        TokenKind::String,
        TokenKind::PointComma,
        TokenKind::Newline,
        TokenKind::Identifier,
        TokenKind::PlusEquals,
        TokenKind::String,
      ]
    );
  }

  #[test]
  fn basic_definition_expansion() {
    let output = scan_test("define VALUE as 42\nVALUE");
    assert!(output.errors.is_empty());
    assert_eq!(output.tokens.last().map(|token| token.kind), Some(TokenKind::Number));
  }

  #[test]
  fn definition_accepts_underscore_name() {
    let output = scan_test("define _PIN as 12\n_PIN");
    assert!(output.errors.is_empty());
    assert_eq!(output.tokens.last().map(|token| token.kind), Some(TokenKind::Number));
  }

  #[test]
  fn existing_definition_is_expanded_in_another_definition() {
    let output = scan_test("define ONE as 1\ndefine TWO as ONE + 2\nTWO");
    assert!(output.errors.is_empty());
    assert_eq!(
      output
        .tokens
        .iter()
        .filter(|token| token.kind != TokenKind::Newline)
        .map(|token| token.kind)
        .collect::<Vec<_>>(),
      vec![TokenKind::Number, TokenKind::Plus, TokenKind::Number]
    );
  }

  #[test]
  fn multiline_definition_continuation() {
    let output = scan_test("define SUM as 1 + \\\n 2\nSUM");
    assert!(output.errors.is_empty());
    assert_eq!(
      output
        .tokens
        .iter()
        .filter(|token| token.kind != TokenKind::Newline)
        .map(|token| token.kind)
        .collect::<Vec<_>>(),
      vec![TokenKind::Number, TokenKind::Plus, TokenKind::Number]
    );
  }

  #[test]
  fn definition_at_eof_is_valid() {
    let output = scan_test("define VALUE as 42");
    assert!(output.errors.is_empty());
  }

  #[test]
  fn trailing_backslash_in_definition_reports_error() {
    let output = scan_test("define VALUE as 42\\");
    assert_eq!(output.errors.len(), 1);
    assert_eq!(output.errors[0].message, "Expect a newline after a '\\'.");
  }

  #[test]
  fn missing_as_reports_error() {
    let output = scan_test("define VALUE 42");
    assert_eq!(output.errors.len(), 1);
    assert_eq!(output.errors[0].message, "Expect 'as' after definition name.");
  }

  #[test]
  fn crlf_multiline_definition_continuation() {
    let output = scan_test("define SUM as 1 + \\\r\n 2\r\nSUM");
    assert!(output.errors.is_empty());
    assert_eq!(
      output
        .tokens
        .iter()
        .filter(|token| token.kind != TokenKind::Newline)
        .map(|token| token.kind)
        .collect::<Vec<_>>(),
      vec![TokenKind::Number, TokenKind::Plus, TokenKind::Number]
    );
  }

  #[test]
  fn definition_preserves_newline_tokens() {
    let output = scan_test("define a13 as function\n\na13 add(){1+2}\n");
    assert!(output.errors.is_empty());
    assert_eq!(output.tokens.iter().filter(|token| token.kind == TokenKind::Newline).count(), 3);
  }

  #[test]
  fn sample_preserves_newlines_between_statements() {
    let output = scan_test(
      "// This is a comment\n\
       define a13 as function\n\
       \n\
       a13 add(){1+2}\n\
       \n\
       function addA_plusB (arg1, arg2) {\n\
         return arg1 + arg2\n\
       }\n\
       print addA_plusB(5, 1.00001)",
    );
    assert!(output.errors.is_empty());
    assert_eq!(output.tokens.iter().filter(|token| token.kind == TokenKind::Newline).count(), 8);
  }

  #[test]
  fn number_errs() {
    let output: ScanOutput = scan_test("123 0 0.123 0. .123 1.");
    assert_eq!(output.errors.len(), 2);
    assert_eq!(output.tokens[2].kind, TokenKind::Number);
  }

  #[test]
  fn analog_scanning() {
    let output = scan_test("A12, A 12, A9, A0, A1.2, A(1+3), A133");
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
    let output = scan_test("// comment\r\n/* first */\r\n");
    assert!(output.errors.is_empty());
    assert_eq!(
      output.tokens.iter().map(|token| token.kind).collect::<Vec<_>>(),
      vec![TokenKind::Newline, TokenKind::Newline]
    );
  }

  #[test]
  fn unterminated_block_comment_reports_error() {
    let output = scan_test("/* unterminated");
    assert_eq!(output.errors.len(), 1);
    assert_eq!(output.errors[0].message, "Unterminated block comment.");
  }

  #[test]
  fn newline() {
    let output: super::ScanOutput = scan_test(".\n\n,");
    assert_eq!(output.errors.len(), 0);
    assert_eq!(output.tokens[1].kind, TokenKind::Newline);
  }

  #[test]
  fn comment_leaves_newline() {
    let output: ScanOutput = scan_test("//comment\n,");
    assert_eq!(output.errors.len(), 0);
    assert_eq!(output.tokens[0].kind, TokenKind::Newline);
  }

  #[test]
  fn block_comment_leaves_newline() {
    let output: super::ScanOutput = scan_test("/*comm\nent*/\n,");
    assert_eq!(output.errors.len(), 0);
    assert_eq!(output.tokens[0].kind, TokenKind::Newline);
  }

  #[test]
  fn one_and_two_char_tokens() {
    let output: super::ScanOutput = scan_test(
      "\\\\ , . ; : ( ) [ ] { } + ++ += - -- -= * *= / /= ^ ^= ! != = == < <= > >= % %= & && &= | || |=\n",
    );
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
