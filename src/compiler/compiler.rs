use std::{
  collections::{HashMap, HashSet},
  rc::Rc,
};

use crate::compiler::scanner::Scanner;

use super::{object::*, token::*, value::Value, vm::VM};

pub struct Local {
  pub name: Token,
  pub depth: u32,
}

pub enum FunctionType {
  Function,
  Script,
}

pub struct Compiler {
  enclosing: Rc<Compiler>,

  kind: FunctionType,
  function: ObjFunction,
  locals: Vec<Local>,
  scope_depth: u32,
}

pub struct Parser {
  pub tokens: Vec<Token>,

  breaks_to_patch: Vec<usize>,
  continues_to_patch: Vec<usize>,

  pub is_valid_program: bool,
  had_error: bool,
  is_in_loop: bool,
  pub needs_arduino: bool,

  pub string_pool: Rc<Interner>,
  globals: Rc<HashMap<String, Value>>,
  declared_globals: Rc<HashMap<String, Value>>,

  root_compiler: Compiler,
  current_compiler: Rc<Compiler>,
}

impl Parser {
  fn new(vm: &mut VM, scanner: Scanner) -> Self {
    // Store the generated tokens into this Parser.
    let mut globals = Rc::new(vm.globals);
    let mut compiler = Rc::new(Compiler::new());
    Self {
      tokens: scanner.tokens,
      breaks_to_patch: Vec::new(),
      continues_to_patch: Vec::new(),
      is_valid_program: true,
      had_error: false,
      is_in_loop: false,
      needs_arduino: false,
      string_pool: Rc::new(vm.interner),
      globals: globals.clone(),
      declared_globals: globals.clone(),
      root_compiler: compiler.clone(),
      current_compiler: compiler.clone(),
    }
  }
}
