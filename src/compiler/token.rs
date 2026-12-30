use std::format;

use crate::compiler::object::{Interner, Symbol};

const LEXEMES: [&str; 76] = [
  "IDENTIFIER",
  "NUMBER",
  "STRING",
  "NULL",
  // Control flow
  "IF",
  "THEN",
  "ELSE",
  "SWITCH",
  "CASE",
  "DEFAULT",
  "DO",
  "WHILE",
  "FOR",
  "LOOP",
  "RETURN",
  "BREAK",
  "CONTINUE",
  "FUNCTION",
  "FALSE",
  "TRUE",
  // Arduino operations
  "SETPIN",
  "ANALOG",
  "READPIN",
  "DELAY",
  "PRINT",
  "MICROSECONDS",
  "MILLISECONDS",
  "SECONDS",
  "MINUTES",
  "HOURS",
  // Functions & keywords
  "DEFINE",
  "AS",
  "TO",
  // Operators
  "PLUS",
  "MINUS",
  "SLASH",
  "STAR",
  "POWER",
  "AND",
  "NOT",
  "OR",
  "XOR",
  // One-character tokens
  "BACKSLASH",
  "COMMA",
  "POINT_COMMA",
  "COLON",
  "DOT",
  "PERCENT",
  "LEFT_SQUARE_BRACKET",
  "RIGHT_SQUARE_BRACKET",
  "LEFT_ROUND_BRACKET",
  "RIGHT_ROUND_BRACKET",
  "LEFT_SQUIGGLY_BRACKET",
  "RIGHT_SQUIGGLY_BRACKET",
  "LESS",
  "GREATER",
  // Two-character tokens
  "EQUALS_EQUALS",
  "GREATER_EQUALS",
  "LESS_EQUALS",
  "NOT_EQUALS",
  "EQUALS",
  "MINUS_EQUALS",
  "PLUS_EQUALS",
  "SLASH_EQUALS",
  "STAR_EQUALS",
  "POWER_EQUALS",
  "AND_EQUALS",
  "OR_EQUALS",
  "PERCENT_EQUALS",
  "PLUS_PLUS",
  "MINUS_MINUS",
  "AND_AND",
  "OR_OR",
  "NEWLINE",
  "ERROR",
  "EOF",
];

#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenKind {
  Identifier,
  Number,
  String,
  Null,

  //Control Flow
  If,
  Then,
  Else,
  Switch,
  Case,
  Default,
  Do,
  While,
  For,
  Loop,
  Return,
  Break,
  Continue,
  Function,
  False,
  True,

  //Arduino Operations
  Setpin,
  Analog,
  Readpin,
  Delay,
  Print,
  Microseconds,
  Milliseconds,
  Seconds,
  Minutes,
  Hours,

  //Functions & Keywords
  Define,
  As,
  To,

  //Operators
  Plus,
  Minus,
  Slash,
  Star,
  Power,
  And,
  Not,
  Or,
  Xor,

  //One Character Tokens
  Backslash,
  Comma,
  PointComma,
  Colon,
  Dot,
  Percent,
  LeftSquareBracket,
  RightSquareBracket,
  LeftRoundBracket,
  RightRoundBracket,
  LeftSquigglyBracket,
  RightSquigglyBracket,
  Less,
  Greater,

  //Two Character Tokens
  EqualsEquals,
  GreaterEquals,
  LessEquals,
  NotEquals,

  Equals,
  MinusEquals,
  PlusEquals,
  SlashEquals,
  StarEquals,
  PowerEquals,
  AndEquals,
  OrEquals,
  PercentEquals,

  PlusPlus,
  MinusMinus,
  AndAnd,
  OrOr,
  Newline,
  /*Error,*/
  //Eof, // This token is not produced by the scanner
}

#[derive(Debug, Clone)]
pub struct Token {
  pub kind: TokenKind,
  pub lexeme: Symbol,
  pub line: u32,
  pub col: u32,
  pub length: u32,
}

impl Token {
  pub fn print(&self, interner: &Interner) -> String {
    let kind = LEXEMES.get(self.kind as usize).copied().unwrap_or("UNKNOWN");

    match self.kind {
      TokenKind::Identifier | TokenKind::Number | TokenKind::String => {
        format!("{kind} '{}'", interner.resolve(self.lexeme))
      }
      _ => format!("{kind}"),
    }
  }

  pub fn is_assignment_token(&self) -> bool {
    self.kind >= TokenKind::Equals && self.kind <= TokenKind::PercentEquals
  }

  pub fn is_statement_token(&self) -> bool {
    match self.kind {
      TokenKind::If
      | TokenKind::Else
      | TokenKind::Switch
      | TokenKind::Case
      | TokenKind::Default
      | TokenKind::Do
      | TokenKind::While
      | TokenKind::For
      | TokenKind::Loop
      | TokenKind::Return
      | TokenKind::Break
      | TokenKind::Continue
      | TokenKind::Function
      | TokenKind::Setpin
      | TokenKind::Readpin
      | TokenKind::Delay
      | TokenKind::Print
      | TokenKind::Define
      | TokenKind::PointComma
      | TokenKind::Newline => true,
      _ => false,
    }
  }

  pub fn identifier_equals(&self, b: &Token) -> bool {
    if self.length != b.length { false } else { self.lexeme == b.lexeme }
  }
}

#[cfg(test)]
mod tests {
  use crate::compiler::object::Interner;

  use super::{Token, TokenKind};

  #[test]
  fn print_formats_token_kind_lexeme_and_location() {
    let mut interner: Interner = Interner::new();
    let token: Token = Token {
      kind: TokenKind::Identifier,
      lexeme: interner.intern("led"),
      line: 2,
      col: 4,
      length: 3,
    };

    assert_eq!(token.print(&interner), "IDENTIFIER 'led'");
  }
}
