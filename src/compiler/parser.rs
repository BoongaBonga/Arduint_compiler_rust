use std::{
  collections::{HashMap, HashSet},
  println,
  rc::Rc,
  sync::Mutex,
  todo,
};

use crate::{
  cmd_line_flags::CMD_FLAGS,
  compiler::{
    chunk::{Chunk, OpCode},
    scanner::Scanner,
    vm::GlobalState,
  },
  error_handling::{ArduintErr, ErrorKind, Span},
};

use super::{object::*, token::*, value::Value, vm::VM};

enum Precedence {
  NONE,
  PROGRAM,    // S -> E
  EXPRESSION, // E -> A
  ASSIGN,     // A -> O | NAME = E
  LOR,        // O -> N | O or N
  LAND,       // N -> C | N and C
  COMPARISON, // C -> R | C == R
  BOR,        // R -> X | R '|' X
  BXOR,       // X -> D | X xor D
  BAND,       // D -> M | D '&' M
  SUM,        // M -> F | M + F
  FACTOR,     // F -> U | F * U
  UNARY,      // U -> P | -U | !U
  POWER,      // P -> T | G ^ P
  POSTFIX,    // T -> G | T++
  GROUPING,   // G -> L | ( E )
  CALL,       // L -> A | L() | L.L
  ATOM,       // A -> V | NAME
}

enum AtomType {
  Name,
  Value,
}

enum Position {
  Prefix,
  Infix,
  Postfix,
}

enum ReturnSide {
  LHS,
  RHS,
}

struct ParseRule {
  prefix: OpCode,
  infix: OpCode,
  postfix: OpCode,
}

pub struct Local {
  pub name: Token,
  pub depth: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionType {
  Function,
  Script,
}

pub struct Compiler {
  kind: FunctionType,
  function: ObjFunction,
  locals: Vec<Local>,
  scope_depth: u32,
}

pub struct Parser<'a> {
  tokens: Vec<Token>,
  index: usize,

  breaks_to_patch: Vec<usize>,
  continues_to_patch: Vec<usize>,

  pub is_valid_program: bool, // Global indicator of whether an error has been encountered
  had_error: bool,            // Local indicator of errors (gets synced after a statement)
  is_in_loop: bool,

  global_state: &'a mut GlobalState,

  compilers: Vec<Compiler>,
  errors: Vec<ArduintErr>,
}

impl Compiler {
  fn new(interner: &mut Interner, kind: FunctionType, name: &str) -> Self {
    let initial_local = Local {
      name: Token {
        kind: TokenKind::Identifier,
        lexeme: String::new(),
        line: 0,
        col: 0,
        length: 0,
      },
      depth: 0,
    };

    Self {
      kind,
      function: ObjFunction::new(interner.intern(name), 0),
      locals: vec![initial_local],
      scope_depth: 0,
    }
  }
}

impl<'a> Parser<'a> {
  fn new(state: &'a mut GlobalState, scanner: Scanner) -> Self {
    // Store the generated tokens into this Parser.
    let compiler = Compiler::new(&mut state.strings, FunctionType::Script, "");
    Self {
      tokens: scanner.tokens,
      index: 0,
      breaks_to_patch: Vec::new(),
      continues_to_patch: Vec::new(),
      is_valid_program: true,
      had_error: false,
      is_in_loop: false,
      global_state: state,
      compilers: vec![compiler],
      errors: Vec::new(),
    }
  }

  /// There must always be a compiler on top of teh stack to call this
  fn current_compiler_mut(&mut self) -> &mut Compiler {
    self.compilers.last_mut().unwrap()
  }
  fn current_compiler(&self) -> &Compiler {
    self.compilers.last().unwrap()
  }

  fn current_chunk_mut(&mut self) -> &mut Chunk {
    &mut self.compilers.last_mut().unwrap().function.chunk
  }
  fn current_chunk(&self) -> &Chunk {
    &self.compilers.last().unwrap().function.chunk
  }

  fn start_compiler(&mut self, kind: FunctionType) {
    let name = if kind == FunctionType::Function {
      match self.previous() {
        Some(token) => token.lexeme.clone(),
        None => {
          self.error_at_current("Expected a function name before starting its compiler.");
          return;
        }
      }
    } else {
      String::new()
    };

    let compiler = Compiler::new(&mut self.global_state.strings, kind, &name);
    self.compilers.push(compiler);
  }

  fn end_compiler(&mut self) -> Option<ObjFunction> {
    if self.compilers.is_empty() {
      return None;
    }

    // Print generated chunk once finished if in debug mode
    if CMD_FLAGS.get().unwrap().debug_parser {
      println!(
        "{}",
        self.compilers.last().unwrap().function.chunk.print(&self.global_state.strings)
      );
    }

    self.emit_return();
    self.compilers.pop().map(|compiler| compiler.function)
  }

  fn is_at_end(&self) -> bool {
    self.index >= self.tokens.len()
  }

  fn peek(&self) -> Option<&Token> {
    self.tokens.get(self.index)
  }
  fn previous(&self) -> Option<&Token> {
    if self.index == 0 { None } else { self.tokens.get(self.index - 1) }
  }
  fn previous_non_newline(&self) -> Option<&Token> {
    let end = self.index.min(self.tokens.len());
    self.tokens[..end].iter().rev().find(|token| token.kind != TokenKind::Newline)
  }
  fn peek_behind(&self, offset: usize) -> Option<&Token> {
    self.index.checked_sub(offset).and_then(|i| self.tokens.get(i))
  }
  fn peek_ahead(&self, offset: usize) -> Option<&Token> {
    self.index.checked_add(offset).and_then(|i| self.tokens.get(i))
  }

  fn next(&mut self) -> Option<&Token> {
    if self.index >= self.tokens.len() {
      return None;
    }
    self.index += 1;
    Some(self.previous().unwrap())
  }

  fn emit_op(&mut self, op: OpCode) {
    let line = match self.previous_non_newline() {
      Some(t) => t.line,
      None => 0,
    };
    self.current_chunk_mut().write_op(op, line);
  }
  fn emit_ops(&mut self, op1: OpCode, op2: OpCode) {
    let line = match self.previous_non_newline() {
      Some(t) => t.line,
      None => 0,
    };
    let chunk = self.current_chunk_mut();
    chunk.write_op(op1, line);
    chunk.write_op(op2, line);
  }

  fn emit_op_u8(&mut self, op: u8) {
    let line = match self.previous_non_newline() {
      Some(t) => t.line,
      None => 0,
    };
    self.current_chunk_mut().write_byte(op, line);
  }
  fn emit_op_u16(&mut self, op: u16) {
    let line = match self.previous_non_newline() {
      Some(t) => t.line,
      None => 0,
    };
    let chunk = self.current_chunk_mut();
    chunk.write_byte((op >> 8) as u8, line);
    chunk.write_byte((op & 0xff) as u8, line);
  }

  fn emit_return(&mut self) {
    self.emit_ops(OpCode::Null, OpCode::Return);
  }

  fn skip_whitespace(&mut self) {
    while self.peek().is_some_and(|t| t.kind == TokenKind::Newline) {
      self.next();
    }
  }

  fn error_state(&mut self) {
    self.had_error = true;
    self.is_valid_program = false;
  }
  fn error_at_current(&mut self, message: &str) {
    self.error_state();
    self.errors.push(ArduintErr {
      kind: ErrorKind::Compile,
      span: self.peek().map(Span::from),
      message: message.into(),
    });
  }
  fn error_unexpected_token(&mut self, token: &Token) {
    self.error_state();
    self.errors.push(ArduintErr::new(
      ErrorKind::Compile,
      format!("Unexpected token: '{}'.", token.lexeme),
      Some(token.into()),
    ));
  }

  fn consume(&mut self, expected: TokenKind, message: &str) -> bool {
    self.skip_whitespace();

    let current = self.peek();
    if current.is_some_and(|t| t.kind == expected) {
      self.next();
      return true;
    }

    self.errors.push(ArduintErr {
      kind: ErrorKind::Compile,
      span: current.map(Span::from),
      message: message.into(),
    });
    self.error_state();

    self.next();
    return false;
  }

  fn check(&self, expected: TokenKind) -> bool {
    self.peek().is_some_and(|t| t.kind == expected)
  }

  fn check_cons(&mut self, expected: TokenKind) -> bool {
    if !self.check(expected) {
      false
    } else {
      self.next();
      true
    }
  }

  fn skip_to_newline(&mut self) {
    while self.peek().is_some_and(|t| t.kind != TokenKind::Newline) {
      self.next();
    }
  }

  /// Emits a jump instruction. returns the index at which a temporary value was placed.
  fn emit_jump(&mut self, instruction: OpCode) -> usize {
    self.emit_op(instruction);
    self.emit_ops(OpCode::Error, OpCode::Error);
    self.current_chunk().bytecode.len() - 2
  }

  /// Patches a previously emitted jump instruction. Takes the returned offset of the emit_jump()
  fn patch_jump(&mut self, offset: usize) {
    // -2 to adjust for the bytecode for the jump offset itself.
    let jump = self.current_chunk().bytecode.len() - offset - 2;

    if jump > u16::MAX as usize {
      self.error_at_current("Too much code to jump over.");
      return;
    }

    let bytecode = &mut self.current_chunk_mut().bytecode;
    bytecode[offset] = ((jump >> 8) & 0xff) as u8;
    bytecode[offset + 1] = (jump & 0xff) as u8;
  }

  /// Emits either the op8 or the op16 instruction depending on the size of 'bytes'.
  /// Always emits bytes aswell afterward.
  fn emit_8_or_16_bytes(&mut self, bytes: u16, op8: OpCode, op16: OpCode) {
    if bytes > u8::MAX as u16 {
      self.emit_op(op16);
      self.emit_op_u16(bytes);
    } else {
      self.emit_op_u16((op8 as u16) << 8 | bytes as u16);
    }
  }

  fn match_assignment_token(&mut self) -> bool {
    let is_assignment = self.peek().is_some_and(|t| t.is_assignment_token());
    if is_assignment {
      self.next();
    }
    is_assignment
  }
}
