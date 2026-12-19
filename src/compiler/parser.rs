use std::{
  collections::{HashMap, HashSet},
  panic, println,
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
  pub name: Symbol,
  pub depth: isize,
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
  scope_depth: usize,
}

pub struct Parser<'a> {
  tokens: Vec<Token>,
  index: usize,

  breaks_to_patch: Vec<Vec<usize>>, // Breaks must jump forward -> indirection
  continue_indices: Vec<usize>,     // We already know where these end up

  pub is_valid_program: bool, // Global indicator of whether an error has been encountered
  had_error: bool,            // Local indicator of errors (gets synced after a statement)
  is_in_loop: bool,

  global_state: &'a mut GlobalState,

  compilers: Vec<Compiler>,
  errors: Vec<ArduintErr>,
}

impl Compiler {
  fn new(interner: &mut Interner, kind: FunctionType, name: &str) -> Self {
    let initial_local = Local { name: interner.intern(""), depth: 0 };

    Self {
      kind,
      function: ObjFunction::new(interner.intern(name), 0),
      locals: vec![initial_local],
      scope_depth: 0,
    }
  }

  /// Adds a local to the current compiler's locals
  fn add_local(&mut self, symbol: Symbol, name: &Token) -> Result<(), ArduintErr> {
    if self.locals.len() == u8::MAX as usize {
      return Err(ArduintErr {
        kind: ErrorKind::Compile,
        span: Some(name.into()),
        message: "Too many locals in one block.".into(),
      });
    }

    self.locals.push(Local { name: symbol, depth: -1 });
    Ok(())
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
      continue_indices: Vec::new(),
      is_valid_program: true,
      had_error: false,
      is_in_loop: false,
      global_state: state,
      compilers: vec![compiler],
      errors: Vec::new(),
    }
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
      self.default_error("Tried ending non-existing compiler.");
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

  fn enter_loop(&mut self, continue_index: usize) {
    self.breaks_to_patch.push(Vec::new());
    self.continue_indices.push(continue_index);
  }

  fn exit_loop(&mut self, break_index: usize) {
    let Some(break_vec) = self.breaks_to_patch.pop() else {
      self.default_error("Tried exiting non-existing loop.");
      return;
    };
    self.continue_indices.pop();

    // Loop through the break indices to patch
    for index in break_vec {
      // Calculate offset (We can safely assume jump < u16::MAX since loops can't be
      // that big) to jump forward to
      let offset: usize = break_index - index - 2;
      let bytecode = &mut self.current_chunk_mut().bytecode;
      bytecode[index + 1] = (offset >> 8) as u8;
      bytecode[index + 2] = offset as u8;
    }
  }

  /// Hands back the index it which the local with the given name is stored. If it isn't stored already, returns -1.
  fn resolve_local(&mut self, name: &Token) -> isize {
    let mut error: bool = false;
    // Loop through locals, checking if this name is already present
    for (i, local) in self.current_compiler().locals.iter().enumerate().rev() {
      let local_name: &str = self.global_state.strings.resolve(local.name);

      if name.lexeme == local_name {
        // If it is, also check if this is in the identifier's initialisation.
        if local.depth == -1 {
          error = true;
          break;
        }
        return i as isize;
      }
    }
    if error {
      self.error_from_token(name, "Can't read local variable in it's own initialiser.");
    }
    -1 // Not found
  }

  /// Returns whether or not this global exists already. (whether or not it's declared already)
  fn global_exists(&mut self, name: &Token) -> bool {
    let name = self.global_state.strings.intern(&name.lexeme);
    self.global_state.globals.contains(&name) || self.global_state.declared_globals.contains(&name)
  }

  /// Returns a constant table index from an identifier token.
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

  /// Declare a new (local) variable. If in global scope, returns immediately.
  /// Must have consumed name token before calling this function!
  fn declare_variable(&mut self) {
    if self.current_compiler().scope_depth == 0 {
      return;
    }

    let Some(name) = self.index.checked_sub(1).and_then(|index| self.tokens.get(index)) else {
      self.default_error("Cannot declare a local variable without a name token.");
      return;
    };

    // Check if there's already a variable with this name?

    let symbol = self.global_state.strings.intern(&name.lexeme);
    let result = self.compilers.last_mut().unwrap().add_local(symbol, name);
    if let Err(error) = result {
      self.error_state();
      self.errors.push(error);
    }
  }

  /// Creates a new variable (global or local) and returns it's index in the constant table or the local vec.
  fn parse_variable(&mut self) -> usize {
    self.declare_variable();

    let compiler = self.current_compiler();

    // If we're in local scope, return the newly created local from declare_variable()
    if compiler.scope_depth > 0 {
      compiler.locals.len() - 1
    } else {
      // Otherwise, return a new global constant
      let Some(name) = self.index.checked_sub(1).and_then(|index| self.tokens.get(index)) else {
        panic!("Cannot call parse_variable without token in front.");
      };

      let name = self.global_state.strings.intern(&name.lexeme);
      self.identifier_constant(name)
    }
  }

  /// Mark the local in <slot> as initialised.
  fn mark_local_initialised(&mut self, slot: usize) {
    // Globals can be accessed without being initialised
    let c = self.current_compiler_mut();
    if c.scope_depth == 0 {
      return;
    }
    c.locals[slot].depth = c.scope_depth as isize;
  }

  /// Mark the last pushed local initialised.
  fn mark_initialised(&mut self) {
    self.mark_local_initialised(self.current_compiler().locals.len());
  }

  fn define_variable(&mut self, global: u8) {
    if self.current_compiler().scope_depth > 0 {
      self.mark_initialised();
    } else {
      self.emit_op(OpCode::DefineGlobal);
      self.emit_op_u8(global);
    }
  }
}
