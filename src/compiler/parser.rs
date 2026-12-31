use std::{collections::HashMap, println, rc::Rc, unreachable};

use crate::{
  cmd_line_flags::CMD_FLAGS,
  compiler::{
    chunk::{Chunk, OpCode},
    vm::GlobalState,
  },
  error_handling::{ArduintErr, ErrorKind, Span},
};

use super::{object::*, token::*, value::Value};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Precedence {
  NONE,
  ASSIGNMENT, // = += -= ...
  OR,         // or
  AND,        // and
  EQUALITY,   // == !=
  COMPARISON, // < > <= >=
  BITWISE,    // & |
  TERM,       // + -
  FACTOR,     // * /
  UNARY,      // ! -
  POWER,      // ^
  CREMENT,    // ++ --
  CALL,       // . ()
  PRIMARY,
}

impl TryFrom<u8> for Precedence {
  type Error = ();

  fn try_from(value: u8) -> Result<Self, Self::Error> {
    match value {
      0 => Ok(Self::NONE),
      1 => Ok(Self::ASSIGNMENT),
      2 => Ok(Self::OR),
      3 => Ok(Self::AND),
      4 => Ok(Self::EQUALITY),
      5 => Ok(Self::COMPARISON),
      6 => Ok(Self::BITWISE),
      7 => Ok(Self::TERM),
      8 => Ok(Self::FACTOR),
      9 => Ok(Self::UNARY),
      10 => Ok(Self::POWER),
      11 => Ok(Self::CREMENT),
      12 => Ok(Self::CALL),
      13 => Ok(Self::PRIMARY),
      _ => Err(()),
    }
  }
}

impl TryFrom<Precedence> for u8 {
  type Error = std::convert::Infallible;

  fn try_from(value: Precedence) -> Result<Self, Self::Error> {
    Ok(value as u8)
  }
}

#[cfg(test)]
mod tests {
  use super::{Parser, Precedence};
  use crate::compiler::{
    chunk::OpCode,
    token::{Token, TokenKind},
    vm::GlobalState,
  };

  #[test]
  fn precedence_conversion_matches_discriminants() {
    let precedences = [
      Precedence::NONE,
      Precedence::ASSIGNMENT,
      Precedence::OR,
      Precedence::AND,
      Precedence::EQUALITY,
      Precedence::COMPARISON,
      Precedence::BITWISE,
      Precedence::TERM,
      Precedence::FACTOR,
      Precedence::UNARY,
      Precedence::POWER,
      Precedence::CREMENT,
      Precedence::CALL,
      Precedence::PRIMARY,
    ];

    for (value, precedence) in precedences.into_iter().enumerate() {
      assert_eq!(Precedence::try_from(value as u8), Ok(precedence));
      assert_eq!(u8::try_from(precedence), Ok(value as u8));
    }
  }

  #[test]
  fn parses_call_arguments_as_infix_expression() {
    let mut state = GlobalState::new();
    let function_name = state.interner.intern("f");
    let one = state.interner.intern("1");
    let two = state.interner.intern("2");
    let tokens = [
      (TokenKind::Identifier, function_name),
      (TokenKind::LeftRoundBracket, function_name),
      (TokenKind::Number, one),
      (TokenKind::Comma, one),
      (TokenKind::Number, two),
      (TokenKind::RightRoundBracket, function_name),
    ]
    .into_iter()
    .map(|(kind, lexeme)| Token { kind, lexeme, line: 0, col: 0, length: 1 })
    .collect();
    let mut parser = Parser::new(&mut state, tokens);

    parser.parse_precedence(Precedence::ASSIGNMENT, false);

    assert_eq!(parser.index, parser.tokens.len());
    assert_eq!(
      parser.current_chunk().bytecode[parser.current_chunk().bytecode.len() - 2..],
      [OpCode::Call as u8, 2]
    );
    assert!(!parser.had_error);
  }

  #[test]
  fn does_not_consume_next_identifier_as_missing_infix_operator() {
    let mut state = GlobalState::new();
    let printed_name = state.interner.intern("printed");
    let function_name = state.interner.intern("add");
    let one = state.interner.intern("1");
    let two = state.interner.intern("2");
    let three = state.interner.intern("3");
    let four = state.interner.intern("4");
    let tokens = [
      (TokenKind::Identifier, printed_name),
      (TokenKind::Newline, printed_name),
      (TokenKind::Identifier, function_name),
      (TokenKind::LeftRoundBracket, function_name),
      (TokenKind::Number, one),
      (TokenKind::Star, one),
      (TokenKind::LeftRoundBracket, one),
      (TokenKind::Number, two),
      (TokenKind::Plus, two),
      (TokenKind::Number, three),
      (TokenKind::RightRoundBracket, three),
      (TokenKind::Comma, three),
      (TokenKind::Number, four),
      (TokenKind::RightRoundBracket, four),
    ]
    .into_iter()
    .map(|(kind, lexeme)| Token { kind, lexeme, line: 0, col: 0, length: 1 })
    .collect();
    let mut parser = Parser::new(&mut state, tokens);

    parser.parse_precedence(Precedence::ASSIGNMENT, false);
    assert_eq!(parser.peek().map(|token| token.kind), Some(TokenKind::Identifier));

    parser.parse_precedence(Precedence::ASSIGNMENT, false);

    assert_eq!(parser.index, parser.tokens.len());
    assert_eq!(
      &parser.current_chunk().bytecode[parser.current_chunk().bytecode.len() - 2..],
      &[OpCode::Call as u8, 2]
    );
    assert!(!parser.had_error);
  }

  #[test]
  fn prefix_increment_loads_global_value_once() {
    let mut state = GlobalState::new();
    let a = state.interner.intern("a");
    let zero = state.interner.intern("0");
    let tokens = [
      (TokenKind::Identifier, a),
      (TokenKind::Equals, a),
      (TokenKind::Number, zero),
      (TokenKind::Newline, a),
      (TokenKind::PlusPlus, a),
      (TokenKind::Identifier, a),
    ]
    .into_iter()
    .map(|(kind, lexeme)| Token { kind, lexeme, line: 0, col: 0, length: 1 })
    .collect();
    let mut parser = Parser::new(&mut state, tokens);

    while !parser.is_at_end() {
      parser.declaration();
    }

    let bytecode = parser.current_chunk().print(&parser.global_state.interner);
    assert!(!parser.had_error, "{:?}", parser.errors);
    assert_eq!(bytecode.matches("OP_GET_GLOBAL").count(), 1, "{bytecode}");
    assert_eq!(bytecode.matches("OP_SET_GLOBAL").count(), 1, "{bytecode}");
  }

  #[test]
  fn unresolved_global_remains_global_through_later_block_assignment() {
    let mut state = GlobalState::new();
    let b = state.interner.intern("b");
    let zero = state.interner.intern("0");
    let one = state.interner.intern("1");
    let tokens = [
      (TokenKind::LeftSquigglyBracket, b),
      (TokenKind::Identifier, b),
      (TokenKind::PlusPlus, b),
      (TokenKind::Newline, b),
      (TokenKind::Identifier, b),
      (TokenKind::Equals, b),
      (TokenKind::Number, zero),
      (TokenKind::Newline, b),
      (TokenKind::Print, b),
      (TokenKind::Identifier, b),
      (TokenKind::PlusPlus, b),
      (TokenKind::Newline, b),
      (TokenKind::RightSquigglyBracket, b),
      (TokenKind::Newline, b),
      (TokenKind::Identifier, b),
      (TokenKind::Equals, b),
      (TokenKind::Number, one),
    ]
    .into_iter()
    .map(|(kind, lexeme)| Token { kind, lexeme, line: 0, col: 0, length: 1 })
    .collect();
    let mut parser = Parser::new(&mut state, tokens);
    while !parser.is_at_end() {
      parser.declaration();
    }
    parser.check_unresolved_variables();
    let bytecode = parser.current_chunk().print(&parser.global_state.interner);

    assert!(parser.errors.is_empty());
    assert_eq!(bytecode.matches("OP_SET_GLOBAL").count(), 3);
    assert!(!bytecode.contains("OP_GET_LOCAL"));
    assert!(!bytecode.contains("OP_SET_LOCAL"));
  }
}

type ParseFn<'a> = fn(&mut Parser<'a>, can_declare: bool, can_assign: bool);

struct ParseRule<'a> {
  prefix: Option<ParseFn<'a>>,
  infix: Option<ParseFn<'a>>,
  postfix: Option<ParseFn<'a>>,
  precedence: Precedence,
}
impl<'a> ParseRule<'a> {
  fn new(
    prefix: Option<ParseFn<'a>>,
    infix: Option<ParseFn<'a>>,
    postfix: Option<ParseFn<'a>>,
    precedence: Precedence,
  ) -> Self {
    Self { prefix, infix, postfix, precedence }
  }
}

pub struct Local {
  pub name: Symbol,
  pub depth: isize,
}

enum LocalResolution {
  NotFound,
  Found(usize),
  Initializing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionType {
  Function,
  Script,
}

pub struct ParseOutput {
  pub main: ObjFunction,
  pub errors: Vec<ArduintErr>,
}

pub struct Compiler {
  kind: FunctionType,
  function: ObjFunction,
  locals: Vec<Local>,
  scope_depth: usize,
}

struct LoopContext {
  breaks_to_patch: Vec<usize>,
  continues_to_patch: Vec<usize>,
  continue_target: Option<usize>,
  scope_depth: usize,
  compiler_depth: usize,
}

pub struct Parser<'a> {
  tokens: Vec<Token>,
  index: usize,

  loops: Vec<LoopContext>,

  pub had_error: bool, // Global indicator of whether an error has been encountered
  panic_mode: bool,    // Local indicator of errors (gets synced after a statement)

  global_state: &'a mut GlobalState,
  unresolved_globals: HashMap<Symbol, Span>,

  compilers: Vec<Compiler>,
  errors: Vec<ArduintErr>,
}

impl Compiler {
  fn new(interner: &mut Interner, kind: FunctionType, name: Symbol) -> Self {
    let initial_local = Local { name: interner.intern(""), depth: 0 };

    Self { kind, function: ObjFunction::new(name, 0), locals: vec![initial_local], scope_depth: 0 }
  }

  /// Adds a local to the current compiler's locals
  fn add_local(&mut self, symbol: Symbol, name_span: Span) -> Result<(), ArduintErr> {
    if self.locals.len() == u8::MAX as usize {
      return Err(ArduintErr {
        kind: ErrorKind::Compile,
        span: Some(name_span),
        message: "Too many locals in one block.".into(),
      });
    }

    self.locals.push(Local { name: symbol, depth: -1 });
    Ok(())
  }
}

impl<'a> Parser<'a> {
  pub fn new(state: &'a mut GlobalState, tokens: Vec<Token>) -> Self {
    // Store the generated tokens into this Parser.
    let name = state.interner.intern("");
    let compiler = Compiler::new(&mut state.interner, FunctionType::Script, name);
    Self {
      tokens: tokens,
      index: 0,
      loops: Vec::new(),
      had_error: false,
      panic_mode: false,
      unresolved_globals: HashMap::new(),
      global_state: state,
      compilers: vec![compiler],
      errors: Vec::new(),
    }
  }

  fn unescape_str(s: &str) -> Result<String, String> {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();

    while let Some(c) = chars.next() {
      if c == '\\' {
        match chars.next() {
          Some('n') => out.push('\n'),  // Single newline char (0x0A)
          Some('r') => out.push('\r'),  // Single carriage return char (0x0D)
          Some('t') => out.push('\t'),  // Single tab char (0x09)
          Some('0') => out.push('\0'),  // Single null char (0x00)
          Some('\\') => out.push('\\'), // Single backslash char
          Some('"') => out.push('"'),
          Some('\'') => out.push('\''),
          Some(other) => return Err(format!("Unknown escape sequence: \\{}", other)),
          None => return Err("Trailing backslash at end of string".to_string()),
        }
      } else {
        out.push(c);
      }
    }

    Ok(out)
  }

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

  fn current_bytecode_offset(&self) -> usize {
    self.current_chunk().bytecode.len()
  }

  fn start_compiler(&mut self, kind: FunctionType) {
    let name = if kind == FunctionType::Function {
      match self.previous() {
        Some(token) => token.lexeme,
        None => {
          self.error_at_current("Expected a function name before starting its compiler.");
          return;
        }
      }
    } else {
      self.global_state.interner.intern("")
    };

    let compiler = Compiler::new(&mut self.global_state.interner, kind, name);
    self.compilers.push(compiler);
  }

  fn end_compiler(&mut self) -> Option<ObjFunction> {
    if self.compilers.is_empty() {
      self.default_error("Tried ending non-existing compiler.");
      return None;
    }

    // Print generated chunk once finished if in debug mode
    if CMD_FLAGS.get().unwrap().debug_parser {
      let function_sym: Symbol = self.compilers.last().unwrap().function.name;
      let name: &str = self.global_state.interner.resolve(function_sym);

      println!(
        "==== {} ====\n{}",
        if name == "" { "script" } else { name },
        self.compilers.last().unwrap().function.chunk.print(&self.global_state.interner)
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

  fn emit_op_and_u8(&mut self, op: OpCode, byte: u8) {
    let line = match self.previous_non_newline() {
      Some(t) => t.line,
      None => 0,
    };
    let chunk = self.current_chunk_mut();
    chunk.write_op(op, line);
    chunk.write_byte(byte, line);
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
    self.panic_mode = true;
    self.had_error = true;
  }
  fn error_at_current(&mut self, message: &str) {
    self.error_state();
    self.errors.push(ArduintErr {
      kind: ErrorKind::Compile,
      span: self.peek().map(Span::from),
      message: message.into(),
    });
  }
  fn error_at_previous(&mut self, message: &str) {
    self.error_state();
    self.errors.push(ArduintErr {
      kind: ErrorKind::Compile,
      span: self.previous().map(Span::from),
      message: message.into(),
    });
  }
  fn error_unexpected_token(&mut self, token: &Token) {
    let lexeme: &str = self.global_state.interner.resolve(token.lexeme);

    self.errors.push(ArduintErr::new(
      ErrorKind::Compile,
      format!("Unexpected token: '{}'.", lexeme),
      Some(token.into()),
    ));
    self.error_state();
  }
  fn default_error(&mut self, message: &str) {
    self.error_state();
    self.errors.push(ArduintErr::new(ErrorKind::Compile, message, None));
  }
  fn error_from_token(&mut self, token: &Token, message: &str) {
    self.error_state();
    self.errors.push(ArduintErr::new(ErrorKind::Compile, message, Some(token.into())));
  }
  fn error_from_span(&mut self, span: Span, message: &str) {
    self.error_state();
    self.errors.push(ArduintErr::new(ErrorKind::Compile, message, Some(span)));
  }

  /// Consumes a given tokenKind, skips whitespace on it's own
  fn consume(&mut self, expected: TokenKind, message: &str) -> bool {
    self.skip_whitespace();

    let current = self.peek();
    if current.is_some_and(|t| t.kind == expected) {
      self.next();
      return true;
    }

    self.error_at_current(message);

    self.next();
    return false;
  }

  fn check(&self, expected: TokenKind) -> bool {
    self.peek().is_some_and(|t| t.kind == expected)
  }

  fn check_consuming(&mut self, expected: TokenKind) -> bool {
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
    self.current_bytecode_offset() - 2
  }

  /// Patches a previously emitted jump instruction. Takes the returned offset of the emit_jump()
  fn patch_jump(&mut self, offset: usize) {
    // -2 to adjust for the bytecode for the jump offset itself.
    let jump = self.current_bytecode_offset() - offset - 2;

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

  fn begin_scope(&mut self) {
    self.compilers.last_mut().unwrap().scope_depth += 1;
  }

  fn end_scope(&mut self) {
    if self.compilers.len() == 0 {
      self.default_error("Tried ending non-existing scope.");
      return;
    }
    let current = self.compilers.last_mut().unwrap();
    current.scope_depth -= 1;

    let mut pop_count = 0;
    // Find out how many locals we should pop
    while current.locals.len() > 0
      && current.locals.last().unwrap().depth > current.scope_depth as isize
    {
      current.locals.pop();
      pop_count += 1;
    }

    // Emit the pop instructions
    for _ in 0..pop_count {
      self.emit_op(OpCode::Pop);
    }
  }

  fn enter_loop(&mut self, continue_target: Option<usize>) {
    self.loops.push(LoopContext {
      breaks_to_patch: Vec::new(),
      continues_to_patch: Vec::new(),
      continue_target,
      scope_depth: self.current_compiler().scope_depth,
      compiler_depth: self.compilers.len(),
    });
  }

  fn set_continue_target(&mut self, continue_target: usize) {
    let Some(loop_context) = self.loops.last_mut() else {
      self.default_error("Tried setting continue target outside of a loop.");
      return;
    };

    loop_context.continue_target = Some(continue_target);
    let continues_to_patch = std::mem::take(&mut loop_context.continues_to_patch);
    for offset in continues_to_patch {
      self.patch_jump(offset);
    }
  }

  fn exit_loop(&mut self) {
    let Some(loop_context) = self.loops.pop() else {
      self.default_error("Tried exiting non-existing loop.");
      return;
    };

    for offset in loop_context.breaks_to_patch {
      self.patch_jump(offset);
    }

    if !loop_context.continues_to_patch.is_empty() {
      self.error_at_current("Loop has an unresolved continue target.");
      for offset in loop_context.continues_to_patch {
        self.patch_jump(offset);
      }
    }
  }

  fn emit_loop(&mut self, loop_start: usize, loop_span: Span) {
    // The VM applies the offset from the byte after the three-byte instruction.
    let offset: usize = self.current_bytecode_offset() + 3 - loop_start;
    if offset > u16::MAX as usize {
      self.error_from_span(loop_span, "Loop body too large.");
    }

    self.emit_op(OpCode::Loop);
    self.emit_op_u16(offset as u16);
  }

  fn emit_loop_scope_pops(&mut self, scope_depth: usize) {
    let pop_count = self
      .current_compiler()
      .locals
      .iter()
      .rev()
      .take_while(|local| local.depth > scope_depth as isize)
      .count();

    for _ in 0..pop_count {
      self.emit_op(OpCode::Pop);
    }
  }

  fn is_in_current_compiler_loop(&self) -> bool {
    self
      .loops
      .last()
      .is_some_and(|loop_context| loop_context.compiler_depth == self.compilers.len())
  }

  // ------------------------------ Compiling / Parsing ---------------------------------

  /// Finds a local by name, reporting attempts to read it before initialization.
  fn resolve_local(&mut self, name: Symbol, name_span: Span) -> LocalResolution {
    // Loop through locals, checking if this name is already present
    for (i, local) in self.current_compiler().locals.iter().enumerate().rev() {
      if name == local.name {
        // If it is, also check if this is in the identifier's initialisation.
        if local.depth == -1 {
          self.error_from_span(name_span, "Can't read local variable in its own initializer.");
          return LocalResolution::Initializing;
        }
        return LocalResolution::Found(i);
      }
    }
    LocalResolution::NotFound
  }

  /// Returns whether or not this global exists already. (whether or not it's declared already)
  fn global_exists(&mut self, name: &Symbol) -> bool {
    self.global_state.globals.contains(name) || self.global_state.declared_globals.contains(name)
  }

  /// Returns a constant table index from an identifier token.
  // TODO: optimize anti-duplication using hashmaps
  fn identifier_constant(&mut self, name: Symbol) -> usize {
    let chunk: &mut Chunk = self.current_chunk_mut();

    for (i, constant) in chunk.constants.iter().enumerate() {
      if let Value::String(s) = constant {
        if *s == name {
          return i;
        }
      }
    }
    chunk.write_constant(Value::String(name))
  }

  fn is_unresolved_global(&self, name: Symbol) -> bool {
    self.unresolved_globals.contains_key(&name)
  }

  /// Declare a new (local) variable. If in global scope, returns immediately.
  fn declare_local(&mut self, name: Symbol, name_span: Span) -> Option<usize> {
    // TODO: Check if there's already a variable with this name ?
    let result: Result<(), ArduintErr> =
      self.compilers.last_mut().unwrap().add_local(name, name_span);
    if let Err(error) = result {
      self.error_state();
      self.errors.push(error);
      None
    } else {
      Some(self.current_compiler().locals.len() - 1)
    }
  }

  /// Creates a new variable (global) and returns it's index in the constant table or the local vec.
  fn declare_global(&mut self, name: Symbol) -> usize {
    self.global_state.declared_globals.insert(name);
    self.identifier_constant(name)
  }

  /// Mark the local in <slot> as initialised.
  fn mark_local_slot_initialised(&mut self, slot: usize) {
    // Globals can be accessed without being initialised
    let c: &mut Compiler = self.current_compiler_mut();
    c.locals[slot].depth = c.scope_depth as isize;
  }

  /// Checks for unresolved variables and shows errors there.
  fn check_unresolved_variables(&mut self) {
    for (name, span) in self.unresolved_globals.clone() {
      if !self.global_exists(&name) {
        self.error_from_span(
          span,
          &format!("Unknown variable: '{}'.", self.global_state.interner.resolve(name)),
        );
      }
    }
  }

  /// Gets the `get_op` and `set_op` instructions and the argument of a given variable name.
  /// Also resolves and declares the variable.
  ///
  /// - `name`: Name lexeme
  /// - `name_span`: Name token's span for errors
  /// - `can_declare`: Whether new variables can be declared here
  /// - `can_define_local`: Whether this use can introduce a new local variable
  ///
  /// **Returns:**
  /// - `OpCode`: get operation
  /// - `OpCode`: set operation
  /// - `u8`: local slot / constant table index (depending on local/global)
  /// - `bool`: whether the variable already exists
  ///
  /// Note: The returned opcodes may not always be a matching get/set pair for locals in all cases.
  /// For example, in some cases, the get operation may be `GetGlobal` while the set operation is `GetLocal`.
  /// Future maintainers should not assume the returned opcodes are always a matching local get/set pair.
  fn get_variable_ops(
    &mut self,
    name: Symbol,
    name_span: Span,
    can_declare: bool,
    can_define_local: bool,
  ) -> Result<(OpCode, OpCode, u8, bool), ()> {
    // Check locals
    match self.resolve_local(name, name_span) {
      LocalResolution::Found(local_slot) => {
        return Ok((OpCode::GetLocal, OpCode::SetLocal, local_slot as u8, true));
      }
      LocalResolution::Initializing => {
        return Err(());
      }
      LocalResolution::NotFound => (),
    }

    // Check globals
    if self.global_exists(&name) {
      // Reuse the global name in the constant table, then load it.
      let global_index: usize = self.identifier_constant(name);
      return Ok((OpCode::GetGlobal, OpCode::SetGlobal, global_index as u8, true));
    }

    if self.current_compiler().scope_depth > 0 && self.is_unresolved_global(name) {
      let global_index: usize = self.identifier_constant(name);
      return Ok((OpCode::GetGlobal, OpCode::SetGlobal, global_index as u8, false));
    }

    if !can_define_local {
      let global_index: usize = self.identifier_constant(name);
      return Ok((OpCode::GetGlobal, OpCode::SetGlobal, global_index as u8, false));
    }

    if !can_declare {
      self.error_from_span(name_span, "Not allowed to make new variables here.");
      return Err(());
    }

    if self.current_compiler().scope_depth == 0 {
      let global_slot: usize = self.declare_global(name);

      return Ok((OpCode::GetGlobal, OpCode::DefineGlobal, global_slot as u8, false));
    }

    let local_slot: Option<usize> = self.declare_local(name, name_span);

    match local_slot {
      Some(local_slot) => {
        self.mark_local_slot_initialised(local_slot);
        Ok((OpCode::GetGlobal, OpCode::SetLocal, local_slot as u8, false))
      }
      None => Err(()),
    }
  }

  /// Returns the appropriate operation for each in-place assignment token like '+=' => +, '/=' => /, ...
  /// Assumes all input is valid.
  fn get_in_place_assignment_op(token_kind: TokenKind) -> OpCode {
    match token_kind {
      TokenKind::MinusEquals => OpCode::Subtract,
      TokenKind::PlusEquals => OpCode::Add,
      TokenKind::SlashEquals => OpCode::Divide,
      TokenKind::StarEquals => OpCode::Multiply,
      TokenKind::PowerEquals => OpCode::Power,
      TokenKind::AndEquals => OpCode::And,
      TokenKind::OrEquals => OpCode::Or,
      TokenKind::PercentEquals => OpCode::Modulo,
      _ => unreachable!(),
    }
  }

  fn argument_list(&mut self) -> u8 {
    self.skip_whitespace();
    let mut arg_count = 0usize;
    let mut too_many_arguments = false;

    if !self.check(TokenKind::RightRoundBracket) {
      loop {
        self.expression(false);
        self.skip_whitespace();

        arg_count += 1;
        if arg_count > u8::MAX as usize && !too_many_arguments {
          self.error_at_current("Can't have more than 255 arguments.");
          too_many_arguments = true;
        }

        if !self.check_consuming(TokenKind::Comma) {
          break;
        }
      }
    }

    self.consume(TokenKind::RightRoundBracket, "Expect ')' after argument list.");
    arg_count.min(u8::MAX as usize) as u8
  }

  fn call(&mut self, _: bool, _: bool) {
    let arg_count: u8 = self.argument_list();
    self.emit_op_and_u8(OpCode::Call, arg_count);
  }

  //---------------------------- Expressions -------------------------------

  fn get_rule(kind: TokenKind) -> ParseRule<'a> {
    match kind {
      TokenKind::Number
      | TokenKind::False
      | TokenKind::True
      | TokenKind::Null
      | TokenKind::String => ParseRule::new(Some(Parser::value), None, None, Precedence::PRIMARY),
      TokenKind::Identifier => {
        ParseRule::new(Some(Parser::identifier_expression), None, None, Precedence::PRIMARY)
      }
      TokenKind::PlusPlus | TokenKind::MinusMinus => {
        ParseRule::new(Some(Parser::pre_crement_expression), None, None, Precedence::CREMENT)
      }
      TokenKind::LeftRoundBracket => {
        ParseRule::new(Some(Parser::grouping), Some(Parser::call), None, Precedence::CALL)
      }
      TokenKind::Not => ParseRule::new(Some(Parser::unary), None, None, Precedence::UNARY),
      TokenKind::Plus => {
        ParseRule::new(Some(Parser::unary), Some(Parser::binary), None, Precedence::TERM)
      }
      TokenKind::Minus => {
        ParseRule::new(Some(Parser::unary), Some(Parser::binary), None, Precedence::TERM)
      }
      TokenKind::Slash => ParseRule::new(None, Some(Parser::binary), None, Precedence::FACTOR),
      TokenKind::Star => ParseRule::new(None, Some(Parser::binary), None, Precedence::FACTOR),
      TokenKind::Power => ParseRule::new(None, Some(Parser::binary), None, Precedence::POWER),
      TokenKind::And => ParseRule::new(None, Some(Parser::binary), None, Precedence::BITWISE),
      TokenKind::Or => ParseRule::new(None, Some(Parser::binary), None, Precedence::BITWISE),
      TokenKind::EqualsEquals => {
        ParseRule::new(None, Some(Parser::binary), None, Precedence::EQUALITY)
      }
      TokenKind::NotEquals => {
        ParseRule::new(None, Some(Parser::binary), None, Precedence::EQUALITY)
      }
      TokenKind::Less => ParseRule::new(None, Some(Parser::binary), None, Precedence::COMPARISON),
      TokenKind::Greater => {
        ParseRule::new(None, Some(Parser::binary), None, Precedence::COMPARISON)
      }
      TokenKind::LessEquals => {
        ParseRule::new(None, Some(Parser::binary), None, Precedence::COMPARISON)
      }
      TokenKind::GreaterEquals => {
        ParseRule::new(None, Some(Parser::binary), None, Precedence::COMPARISON)
      }
      TokenKind::AndAnd => ParseRule::new(None, Some(Parser::and), None, Precedence::AND),
      TokenKind::OrOr => ParseRule::new(None, Some(Parser::or), None, Precedence::OR),

      _ => ParseRule::new(None, None, None, Precedence::NONE),
    }
  }

  /// Gets called after the variable identifier has been consumed.
  fn assignment_expression(&mut self, name: Symbol, name_span: Span, can_declare: bool) {
    // Get apropriate operations
    let Ok((_, set_op, slot, exists)) = self.get_variable_ops(name, name_span, can_declare, true)
    else {
      self.next(); // Consume '='
      self.expression(can_declare);
      return;
    };

    // emit instructions
    self.next(); // Consume '='
    self.expression(can_declare);

    if !exists && set_op == OpCode::SetLocal {
      // Local definitions become their stack value, so we need to duplicate it to keep it from being popped.
      self.emit_op_and_u8(set_op, slot);
      self.emit_op(OpCode::Clone);
    } else {
      // Otherwise, the expression value is just kept on the stack.
      self.emit_op_and_u8(set_op, slot);
    }
  }

  /// Gets called after the variable identifier has been consumed.
  fn in_place_assignment_expression(&mut self, name: Symbol, name_span: Span, can_declare: bool) {
    // Get apropriate operations
    let Ok((get_op, mut set_op, slot, exists)) =
      self.get_variable_ops(name, name_span, can_declare, false)
    else {
      self.next(); // Consume 'x='
      self.expression(can_declare);
      return;
    };

    // If the variable doesn't exist yet, we assume it's an undefined global and emit set_global's instead.
    // The check at the end will pick up on this.
    if !exists {
      self.unresolved_globals.insert(name, name_span);
      set_op = OpCode::SetGlobal;
    }

    // emit instructions
    let token_kind: TokenKind = self.next().unwrap().kind; // Consume 'x='

    self.emit_op_and_u8(get_op, slot); // Get current value
    self.expression(can_declare); // Get value to add/sub/...
    self.emit_op(Parser::get_in_place_assignment_op(token_kind)); // do the operation
    self.emit_op_and_u8(set_op, slot); // assign back to the variable
  }

  /// Gets called after the variable identifier has been consumed.
  fn post_crement_expression(&mut self, name: Symbol, name_span: Span, can_declare: bool) {
    // Get apropriate operations
    let Ok((get_op, mut set_op, slot, exists)) =
      self.get_variable_ops(name, name_span, can_declare, false)
    else {
      self.next(); // Consume '++' / '--'
      return;
    };

    // If the variable doesn't exist yet, we assume it's an undefined global and emit set_global's instead.
    // The check at the end will pick up on this.
    if !exists {
      self.unresolved_globals.insert(name, name_span);
      set_op = OpCode::SetGlobal;
    }

    let op_token: TokenKind = self.next().unwrap().kind; // Consume '++' / '--'

    // Get variable
    self.emit_op_and_u8(get_op, slot);
    // Save old value, Add 1
    self.emit_ops(OpCode::Clone, OpCode::Push1);
    match op_token {
      TokenKind::PlusPlus => self.emit_op(OpCode::Add),
      TokenKind::MinusMinus => self.emit_op(OpCode::Subtract),
      _ => unreachable!(),
    }
    // Store result
    self.emit_op_and_u8(set_op, slot);
    // Discard new value, leaving old value
    self.emit_op(OpCode::Pop);
  }

  fn pre_crement_expression(&mut self, can_declare: bool, _can_assign: bool) {
    let operator_token: &Token = self.previous().unwrap();
    let op_kind: OpCode = match operator_token.kind {
      TokenKind::PlusPlus => OpCode::Add,
      TokenKind::MinusMinus => OpCode::Subtract,
      _ => {
        self.error_at_previous("Can only increment or decrement variables.");
        return;
      }
    };

    // Consume the name and save the beginning point for errors
    let Some(name_start) = self.peek() else {
      self.error_at_previous("Expected a variable name after '++'.");
      return;
    };
    let name_start: Span = name_start.into();

    // Parse the identifier with a call expression so ++a.b will be ++(a.b)
    self.parse_precedence(Precedence::CALL, can_declare);

    // Report an error if it's not a valid assignment
    let name_token: &Token = self.previous_non_newline().unwrap();
    if name_token.kind != TokenKind::Identifier {
      let mut span: Span = name_token.into();
      span.start_line = name_start.start_line;
      span.start_col = name_start.start_col;

      self.error_from_span(span, "Invalid assignment target.");
      return;
    }
    let (name, name_span) = (name_token.lexeme, Span::from(name_token));

    let Ok((_, mut set_op, slot, exists)) =
      self.get_variable_ops(name, name_span, can_declare, false)
    else {
      return;
    };

    // If the variable doesn't exist yet, we assume it's an undefined global and emit set_global's instead.
    // The check at the end will pick up on this.
    if !exists {
      self.unresolved_globals.insert(name, name_span);
      set_op = OpCode::SetGlobal;
    }

    // Parsing the operand already loaded its value onto the stack.
    self.emit_ops(OpCode::Push1, op_kind);
    self.emit_op_and_u8(set_op, slot);
  }

  /// Parses a simple variable get expression. (like "1 + a")
  /// Gets called after the variable identifier has been consumed.
  fn variable_get_expression(&mut self, name: Symbol, name_span: Span, can_declare: bool) {
    // Get apropriate operations
    let Ok((get_op, _, slot, exists)) = self.get_variable_ops(name, name_span, can_declare, false)
    else {
      return;
    };

    if !exists {
      self.unresolved_globals.insert(name, name_span);
    }

    self.emit_op_and_u8(get_op, slot);
  }

  /// Parses any variable expression. Checks for get, assign, increment, decrement and in-place assignment expressions.
  fn identifier_expression(&mut self, can_declare: bool, can_assign: bool) {
    // Extract name and span
    let name: &Token = self.previous().unwrap();
    let (name, name_span) = (name.lexeme, Span::from(name));

    // Check on any tokens following it
    let Some(current) = self.peek() else {
      self.variable_get_expression(name, name_span, can_declare);
      return;
    };

    match current.kind {
      TokenKind::Equals => {
        if can_assign {
          self.assignment_expression(name, name_span, can_declare);
        } else {
          self.error_at_current("Invalid assignment target.");
          self.next(); // Consume the '='
          return;
        }
      }
      TokenKind::MinusEquals
      | TokenKind::PlusEquals
      | TokenKind::SlashEquals
      | TokenKind::StarEquals
      | TokenKind::PowerEquals
      | TokenKind::AndEquals
      | TokenKind::OrEquals
      | TokenKind::PercentEquals => {
        if can_assign {
          self.in_place_assignment_expression(name, name_span, can_declare);
        } else {
          self.error_at_current("Invalid assignment target.");
          self.next(); // Consume the +=/...
          return;
        }
      }
      TokenKind::PlusPlus | TokenKind::MinusMinus => {
        self.post_crement_expression(name, name_span, can_declare)
      }
      _ => self.variable_get_expression(name, name_span, can_declare),
    }
  }

  fn value(&mut self, _: bool, _: bool) {
    let token = self.previous().unwrap();
    let token_span: Span = token.into();
    let token_lexeme = self.global_state.interner.resolve(token.lexeme);

    let value: Value = match token.kind {
      TokenKind::Number => Value::Number(token_lexeme.parse::<f64>().unwrap_or(0.0)),
      TokenKind::True => Value::Bool(true),
      TokenKind::False => Value::Bool(false),
      TokenKind::Null => Value::Null,
      TokenKind::String => {
        let str = match Parser::unescape_str(&token_lexeme) {
          Ok(s) => s,
          Err(e) => {
            self.error_from_span(token_span, &e);
            return;
          }
        };
        Value::String(self.global_state.interner.intern(&str))
      }
      _ => {
        self.error_from_span(token_span, &format!("Cannot parse a value from '{}'.", token_lexeme));
        return;
      }
    };

    let constants = self.current_chunk().constants.len();
    if constants < u8::MAX as usize {
      self.emit_op_and_u8(OpCode::Constant8, constants as u8);
    } else if constants < u16::MAX as usize {
      self.emit_op(OpCode::Constant16);
      self.emit_op_u16(constants as u16);
    } else {
      self.error_from_span(token_span, "Too many constants.");
    }

    self.current_chunk_mut().write_constant(value);
  }

  fn unary(&mut self, can_declare: bool, _: bool) {
    // Get operator kind and span
    let token: &Token = self.previous().unwrap(); // Token has been checked in expression()
    let (op_kind, op_span) = (token.kind, Span::from(token));

    // Compile the operand
    self.parse_precedence(Precedence::UNARY, can_declare);

    // Emit the operator instruction
    match op_kind {
      TokenKind::Minus => self.emit_op(OpCode::Negate),
      TokenKind::Not => self.emit_op(OpCode::Not),
      TokenKind::Plus => {
        self.error_from_span(
          op_span,
          "Putting a '+' in front of a value is unneccesary and does nothing.",
        );
        return;
      }
      _ => unreachable!(), // Unreachable, this fn will only be called on valid tokens
    }
  }

  fn grouping(&mut self, can_declare: bool, _: bool) {
    self.expression(can_declare);
    self.consume(TokenKind::RightRoundBracket, "Expected a ')' after a grouping.");
  }

  fn binary(&mut self, can_declare: bool, _: bool) {
    let token: &Token = self.previous().unwrap();
    let (op_kind, _) = (token.kind, Span::from(token));

    // We get the parse rule of the operator of the infix binary op
    let rule: ParseRule<'_> = Parser::get_rule(op_kind);

    // We parse the right hand side, with some more/less precedence depending on the op.
    let rhs_precedence: Precedence = if op_kind == TokenKind::Power {
      (rule.precedence as u8 - 1).try_into().unwrap()
    } else {
      (rule.precedence as u8 + 1).try_into().unwrap()
    };

    self.parse_precedence(rhs_precedence, can_declare);

    match op_kind {
      TokenKind::Plus => self.emit_op(OpCode::Add),
      TokenKind::Minus => self.emit_op(OpCode::Subtract),
      TokenKind::Star => self.emit_op(OpCode::Multiply),
      TokenKind::Slash => self.emit_op(OpCode::Divide),
      TokenKind::Power => self.emit_op(OpCode::Power),
      TokenKind::And => self.emit_op(OpCode::And),
      TokenKind::Or => self.emit_op(OpCode::Or),
      TokenKind::Less => self.emit_op(OpCode::Less),
      TokenKind::LessEquals => self.emit_op(OpCode::LessOrEqual),
      TokenKind::Greater => self.emit_op(OpCode::Greater),
      TokenKind::GreaterEquals => self.emit_op(OpCode::GreaterOrEqual),
      TokenKind::NotEquals => self.emit_op(OpCode::NotEquals),
      TokenKind::EqualsEquals => self.emit_op(OpCode::Equals),
      _ => unreachable!(),
    }
  }

  fn and(&mut self, can_declare: bool, _: bool) {
    // If false, immediately jump to end. The result of the and will then be the top stack value
    let end_jump: usize = self.emit_jump(OpCode::JumpIfFalse);

    // If true, check if other side is also true and return the result of the 2nd branch
    self.emit_op(OpCode::Pop);
    self.parse_precedence(Precedence::AND, can_declare);

    self.patch_jump(end_jump);
  }

  fn or(&mut self, can_declare: bool, _: bool) {
    // If true, immediately jump to end. The result of the and will then be the top stack value
    let end_jump: usize = self.emit_jump(OpCode::JumpIfTrue);

    // If false, check if other side is also true and return the result of the 2nd branch
    self.emit_op(OpCode::Pop);
    self.parse_precedence(Precedence::OR, can_declare);

    self.patch_jump(end_jump);
  }

  ///Parses an expression and leaves it's value on the stack.
  fn expression(&mut self, can_declare: bool) {
    self.parse_precedence(Precedence::ASSIGNMENT, can_declare)
  }

  fn parse_precedence(&mut self, precedence: Precedence, can_declare: bool) {
    // PREFIX ___________________
    self.skip_whitespace();

    // Get token kind
    let token_kind = match self.next() {
      None => {
        self.error_at_previous("Expected an expression. (found no token)");
        return;
      }
      Some(t) => t.kind,
    };

    // Get rule
    let rule: ParseRule<'_> = Parser::get_rule(token_kind);

    // Parse prefix
    let Some(prefix_rule) = rule.prefix else {
      self.error_at_current("Expected an expression. (found no valid rule)");
      return;
    };

    // Check and pass down if assignment is allowed here
    let can_assign: bool = precedence as u8 <= Precedence::ASSIGNMENT as u8;
    prefix_rule(self, can_declare, can_assign);

    // INFIX ____________________

    // While the precedence of this call is lower than the precedence of the infix operator, parse infix
    loop {
      self.skip_whitespace();
      let Some(current) = self.peek() else {
        break;
      };
      let current_rule = Parser::get_rule(current.kind);

      if precedence as u8 > current_rule.precedence as u8 {
        break;
      }

      let Some(infix_rule) = current_rule.infix else {
        break;
      };
      self.next();
      infix_rule(self, can_declare, can_assign); // can_assign won't be used here
    }

    // POSTFIX __________________
    self.skip_whitespace();

    // Try getting token kind
    let token_kind = match self.peek() {
      None => return,
      Some(t) => t.kind,
    };

    // Get rule
    let rule: ParseRule<'_> = Parser::get_rule(token_kind);

    // Parse postfix potentially
    let Some(postfix_rule) = rule.postfix else {
      return;
    };

    // If there is a postfix operator, parse it
    self.next();
    postfix_rule(self, can_declare, can_assign);
  }

  //---------------------------- Statements -------------------------------

  fn expression_statement(&mut self, can_declare: bool) {
    self.expression(can_declare);
    self.emit_op(OpCode::Pop);
    self.check_consuming(TokenKind::PointComma); // Maybe consume ';'
  }

  fn block(&mut self) {
    self.next(); // Consume '{'
    self.begin_scope();
    loop {
      self.skip_whitespace();
      if self.is_at_end() || self.check(TokenKind::RightSquigglyBracket) {
        break;
      }
      self.declaration();
    }
    self.end_scope();
    self.consume(TokenKind::RightSquigglyBracket, "Expect '}' after a block.");
  }

  fn function(&mut self, kind: FunctionType) {
    self.start_compiler(kind);
    self.begin_scope(); // No need for endScope(), compiler exits once fn is done

    self.consume(TokenKind::LeftRoundBracket, "Expect '(' after function name.");
    self.skip_whitespace();

    if !self.check(TokenKind::RightRoundBracket) {
      loop {
        let current: &mut Compiler = self.current_compiler_mut();
        current.function.arity += 1;
        if current.function.arity > 255 {
          self.error_at_current("Can't have more than 255 parameters.");
        }

        self.consume(TokenKind::Identifier, "Expect parameter name.");
        let name: &Token = self.previous().unwrap();
        let (name, name_span) = (name.lexeme, Span::from(name));

        if let Some(slot) = self.declare_local(name, name_span) {
          self.mark_local_slot_initialised(slot);
        }

        self.skip_whitespace();
        if !self.check_consuming(TokenKind::Comma) {
          break;
        }
      }
    }

    self.consume(TokenKind::RightRoundBracket, "Expected ')' after parameters.");
    self.block();

    // Get the compiled function and revert to old function
    let function = self.end_compiler().unwrap();
    let constant = self.current_chunk_mut().write_constant(Value::Function(Rc::new(function)));
    self.emit_8_or_16_bytes(constant as u16, OpCode::Constant8, OpCode::Constant16);
  }

  fn function_declaration(&mut self) {
    self.next(); // Consume 'function'
    self.consume(TokenKind::Identifier, "Expected function name after 'function'.");

    // Get name
    let name: &Token = self.previous().unwrap();
    let (name, name_span) = (name.lexeme, Span::from(name));

    if self.current_compiler().scope_depth == 0 {
      let slot: usize = self.declare_global(name);
      // Leaves function object on top of the stack
      self.function(FunctionType::Function);
      // Store the function (stacktop) inside of our global
      self.emit_op_and_u8(OpCode::DefineGlobal, slot as u8);
    } else {
      let Some(slot) = self.declare_local(name, name_span) else {
        self.function(FunctionType::Function);
        self.emit_op(OpCode::Pop);
        return;
      };
      self.mark_local_slot_initialised(slot);
      // Leaves function object on top of the stack
      self.function(FunctionType::Function);
      // The local is already on stack top, where it should be for locals
    }
  }

  fn set_pin_statement(&mut self) {
    self.next(); // Consume 'setPin'
    self.expression(true); // Consume pin
    self.consume(TokenKind::To, "Expected 'to' after pin number.");
    self.expression(true); // Consume value
    self.emit_op(OpCode::Setpin);
    self.global_state.needs_arduino = true;
    self.check_consuming(TokenKind::PointComma);
  }

  fn delay_statement(&mut self) {
    self.next(); // Consume 'delay'
    self.expression(true); // Get delay amount

    let Some(next) = self.next() else {
      self.error_at_current("Expected a time unit after the delay amount. (s, ms, ...)");
      return;
    };

    let delay_op: OpCode = match next.kind {
      TokenKind::Hours => OpCode::DelayH,
      TokenKind::Minutes => OpCode::DelayM,
      TokenKind::Seconds => OpCode::DelayS,
      TokenKind::Milliseconds => OpCode::DelayMs,
      TokenKind::Microseconds => OpCode::DelayMicros,
      _ => {
        self.error_at_previous("Expected a time unit after the delay amount. (s, ms, ...)");
        return;
      }
    };
    self.emit_op(delay_op);
    self.check_consuming(TokenKind::PointComma);
  }

  fn print_statement(&mut self) {
    self.next(); // Consume 'print'
    self.expression(true); // Parse the print expression
    self.emit_op(OpCode::Print); // Print the result
    self.check_consuming(TokenKind::PointComma); // Maybe consume ';'
  }

  fn if_statement(&mut self) {
    self.next(); // Consume 'if'
    self.expression(true); // Condition Expr
    self.consume(TokenKind::Then, "Expected 'then' after if condition.");

    let then_jmp: usize = self.emit_jump(OpCode::JumpIfFalse); // Skip if if false
    self.emit_op(OpCode::Pop); // Pop Condition in If branch

    self.statement(false); // If statement branch

    let else_jmp: usize = self.emit_jump(OpCode::Jump); // Jump over else stmt if cond == true

    self.patch_jump(then_jmp); // Jump here if false
    self.emit_op(OpCode::Pop);
    self.skip_whitespace();
    // Optionally parse an else branch
    if self.check_consuming(TokenKind::Else) {
      self.statement(false);
    }

    self.patch_jump(else_jmp); // Jump here to skip else if true
  }

  fn switch_statement(&mut self) {
    self.next(); // Consume 'switch'
    self.expression(true); // Parse switch value

    self.consume(TokenKind::LeftSquigglyBracket, "Expected '{' after switch value.");

    // Consume cases and emit if / else statements
    let mut exit_jumps: Vec<usize> = Vec::new();

    loop {
      self.skip_whitespace();
      if self.check(TokenKind::Default) {
        break;
      }
      self.consume(TokenKind::Case, "Expected 'case' inside switch block.");

      // The value to match to gets compared to the switch value
      self.expression(false);
      self.emit_op(OpCode::Case);
      // If this is not it, jump to the next case.
      let else_jmp: usize = self.emit_jump(OpCode::JumpIfFalse);
      self.emit_op(OpCode::Pop); // Pop if if branch

      self.consume(TokenKind::Colon, "Expected ':' after 'case'.");
      self.statement(false); // Parse this case's statement

      // Register exitJump offset to be patched
      exit_jumps.push(self.emit_jump(OpCode::Jump));

      // Patch jump over this case's statement block to next case OpCode
      self.patch_jump(else_jmp);
      self.emit_op(OpCode::Pop); // Pop in else branch

      self.skip_whitespace();
      if self.is_at_end() {
        self.error_at_previous("Expected '}' after switch cases.");
        return;
      }

      if self.check_consuming(TokenKind::RightSquigglyBracket) {
        break;
      }
    }

    // Potentially parse a default statement
    if self.check_consuming(TokenKind::Default) {
      self.consume(TokenKind::Colon, "Expect ':' after 'default'.");
      self.statement(false);
      self.consume(TokenKind::RightSquigglyBracket, "Expect '}' after default case.");
    }

    // Patch exit jumps before default case, so they automatically go to default / end
    for offset in exit_jumps {
      self.patch_jump(offset);
    }

    // Pop switch value
    self.emit_op(OpCode::Pop);
  }

  fn loop_statement(&mut self) {
    let loop_span: Span = self.next().unwrap().into();
    let loop_start: usize = self.current_bytecode_offset();

    self.enter_loop(Some(loop_start));
    self.statement(true);
    self.emit_loop(loop_start, loop_span);
    self.exit_loop();
  }

  fn while_statement(&mut self) {
    let loop_span: Span = self.next().unwrap().into();
    let loop_start: usize = self.current_bytecode_offset();

    self.enter_loop(Some(loop_start));
    // It must be certain that define var can be ran repeatedly wihtout negative effects
    self.expression(true);

    let exit_jump: usize = self.emit_jump(OpCode::JumpIfFalse);
    self.emit_op(OpCode::Pop); // Pop if branch

    self.statement(false); // While block might not run
    self.emit_loop(loop_start, loop_span);

    self.patch_jump(exit_jump);
    self.emit_op(OpCode::Pop); // Pop else branch

    self.exit_loop();
  }

  fn do_while_statement(&mut self) {
    let loop_span: Span = self.next().unwrap().into();
    let loop_start: usize = self.current_bytecode_offset();

    self.enter_loop(None);

    self.statement(true); // Will always run

    self.consume(TokenKind::While, "Expect 'while' after do block.");
    self.set_continue_target(self.current_bytecode_offset());

    // It must be certain that define var can be ran repeatedly wihtout negative effects
    self.expression(true);

    let exit_jump: usize = self.emit_jump(OpCode::JumpIfFalse);
    self.emit_op(OpCode::Pop); // Pop if branch
    self.emit_loop(loop_start, loop_span); // Loop around if while cond == true

    self.patch_jump(exit_jump);
    self.emit_op(OpCode::Pop); // Pop else branch

    self.exit_loop();
  }

  fn for_statement(&mut self) {
    let loop_span: Span = self.next().unwrap().into();

    self.begin_scope();

    self.consume(TokenKind::LeftRoundBracket, "Expected '(' after 'for'.");

    // Initialiser // for (<-here
    self.skip_whitespace();
    if !self.check_consuming(TokenKind::PointComma) {
      self.expression(true);
      self.emit_op(OpCode::Pop);
      self.consume(TokenKind::PointComma, "Epected ';' after initialiser.");
    }

    // Loop condition // for ( a = 0 ; <-here
    let mut loop_start: usize = self.current_bytecode_offset();
    let mut exit_jump: isize = -1;

    self.skip_whitespace();
    if !self.check_consuming(TokenKind::PointComma) {
      // This can make a var, since it's a new scope and always runs
      self.expression(true);

      // Jump out of the loop if the condition is false.
      exit_jump = self.emit_jump(OpCode::JumpIfFalse) as isize;
      self.emit_op(OpCode::Pop);

      self.consume(TokenKind::PointComma, "Expect ';' after for condition.");
    }

    // Increment // for ( a = 0; a < 10 ; <-here
    self.skip_whitespace();
    if !self.check_consuming(TokenKind::RightRoundBracket) {
      // We first jump over the increment to run the for body first, then once it returns, instead of going
      // To loop_start (the for condition), we first jump to this increment and then afterwards loop back to
      // the condition.
      let body_jump: usize = self.emit_jump(OpCode::Jump);
      let increment_start: usize = self.current_bytecode_offset();

      self.expression(false); // May not always run
      self.emit_op(OpCode::Pop);

      self.emit_loop(loop_start, loop_span);
      loop_start = increment_start;
      self.patch_jump(body_jump);

      self.consume(TokenKind::RightRoundBracket, "Expect ')' after for clauses.");
    }

    self.enter_loop(Some(loop_start));

    self.statement(false); // Might not always run

    self.emit_loop(loop_start, loop_span);

    if exit_jump != -1 {
      self.patch_jump(exit_jump as usize);
      self.emit_op(OpCode::Pop); // Pop condition else branch
    }

    self.exit_loop();
    self.end_scope();
  }

  fn break_statement(&mut self) {
    let break_span: Span = self.next().unwrap().into();
    if !self.is_in_current_compiler_loop() {
      self.error_from_span(break_span, "Cannot break outside of a loop.");
      return;
    }

    let scope_depth = self.loops.last().unwrap().scope_depth;
    self.emit_loop_scope_pops(scope_depth);

    let offset = self.emit_jump(OpCode::Jump);
    self.loops.last_mut().unwrap().breaks_to_patch.push(offset);
  }

  fn continue_statement(&mut self) {
    let continue_span: Span = self.next().unwrap().into();
    if !self.is_in_current_compiler_loop() {
      self.error_from_span(continue_span, "Cannot continue outside of a loop.");
      return;
    }

    let (scope_depth, continue_target) = {
      let loop_context = self.loops.last().unwrap();
      (loop_context.scope_depth, loop_context.continue_target)
    };
    self.emit_loop_scope_pops(scope_depth);

    if let Some(continue_target) = continue_target {
      self.emit_loop(continue_target, continue_span);
    } else {
      let offset = self.emit_jump(OpCode::Jump);
      self.loops.last_mut().unwrap().continues_to_patch.push(offset);
    }
  }

  fn return_statement(&mut self) {
    self.next(); // Consume 'return' token
    if self.peek().is_none_or(|t| t.is_statement_token()) {
      self.emit_return(); // Return if 
    } else {
      self.expression(false);
      self.emit_op(OpCode::Return);
    }
  }

  fn statement(&mut self, can_declare: bool) {
    self.skip_whitespace();
    let Some(token) = self.peek() else {
      return;
    };

    match token.kind {
      TokenKind::Setpin => self.set_pin_statement(),
      TokenKind::Delay => self.delay_statement(),
      TokenKind::Print => self.print_statement(),
      TokenKind::If => self.if_statement(),
      TokenKind::Switch => self.switch_statement(),
      TokenKind::Loop => self.loop_statement(),
      TokenKind::While => self.while_statement(),
      TokenKind::Do => self.do_while_statement(),
      TokenKind::For => self.for_statement(),
      TokenKind::Break => self.break_statement(),
      TokenKind::Continue => self.continue_statement(),
      TokenKind::Return => self.return_statement(),
      TokenKind::LeftSquigglyBracket => self.block(),
      TokenKind::PointComma => self.error_at_current("Expected statement, but got ';'."),
      _ => self.expression_statement(can_declare),
    }
  }

  fn declaration(&mut self) {
    self.skip_whitespace();
    if self.is_at_end() {
      return;
    }
    let Some(token) = self.peek() else {
      return;
    };

    match token.kind {
      TokenKind::Function => self.function_declaration(),
      _ => self.statement(true),
    }
  }

  fn synchronize(&mut self) {
    self.panic_mode = false;
    while !self.is_at_end() {
      if self.check_consuming(TokenKind::PointComma) || self.check_consuming(TokenKind::Newline) {
        break;
      }

      match self.peek().unwrap().kind {
        TokenKind::Function
        | TokenKind::Print
        | TokenKind::Define
        | TokenKind::For
        | TokenKind::If
        | TokenKind::While
        | TokenKind::Do
        | TokenKind::Break
        | TokenKind::Continue
        | TokenKind::Switch
        | TokenKind::Loop
        | TokenKind::Return
        | TokenKind::Setpin
        | TokenKind::Readpin
        | TokenKind::Delay
        | TokenKind::LeftSquigglyBracket
        | TokenKind::RightRoundBracket
        | TokenKind::RightSquigglyBracket => return, // Found new statement start
        _ => {
          self.next();
          continue;
        }
      }
    }
    self.skip_whitespace();
  }

  pub fn parse(mut self) -> ParseOutput {
    while !self.is_at_end() {
      self.declaration();

      if self.panic_mode {
        self.synchronize();
      }
    }

    if !self.unresolved_globals.is_empty() {
      self.check_unresolved_variables();
    }

    let main: ObjFunction = self.end_compiler().expect("Main compiler should exist.");
    ParseOutput { main, errors: self.errors }
  }
}
