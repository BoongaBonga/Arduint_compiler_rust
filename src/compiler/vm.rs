use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::{object::*, token::*, value::Value};

#[derive(Debug, Clone, Copy)]
pub enum ConversionType {
  Number,
  String,
  Bool,
  Function,
  Native,
  Error,
}

#[derive(Debug, Clone, Copy)]
pub enum InterpretResult {
  Ok,
  CompileError,
  RuntimeError,
}

#[derive(Debug, Clone, Copy)]
pub enum PinMode {
  Input,
  Output,
}

const PIN_COUNT: usize = 20;

#[derive(Debug, Clone, Copy)]
pub enum PinNumber {
  PinD0,
  PinD1,
  PinD2,
  PinD3,
  PinD4,
  PinD5,
  PinD6,
  PinD7,
  PinD8,
  PinD9,
  PinD10,
  PinD11,
  PinD12,
  PinD13,
  PinA0,
  PinA1,
  PinA2,
  PinA3,
  PinA4,
  PinA5,
}

#[derive(Debug, Clone, Copy)]
pub struct PinPosition {
  pub port: u8,
  pub index: u8,
}

/// The callframe's function & slots live as long as the VM does
#[derive(Debug, Clone)]
pub struct CallFrame {
  pub function: Rc<ObjFunction>,
  pub ip: usize,
  pub base_slot: usize,
}

/// A struct holding the current state of the program from the compiler's point of view.
/// (the globals etc. are NOT RUNTIME GLOBALS!!!)
/// Includes:
/// - A string interner
/// - What globals have been defined (can be undeclared, like in functions)
/// - What globals have been declared (assigned a value)
/// - Definitions
/// - Whether Arduino capabalities are needed
pub struct GlobalState {
  pub interner: Interner,
  pub globals: HashSet<Symbol>,
  pub definitions: HashMap<Symbol, Vec<Token>>,
  pub declared_globals: HashSet<Symbol>,
  pub needs_arduino: bool,
}

pub struct VM {
  pub frames: Vec<CallFrame>,
  pub stack: Vec<Value>,

  pub locals: Vec<Value>,
  pub globals: HashMap<Symbol, Value>,

  pub pin_modes: [PinMode; PIN_COUNT],

  pub state: GlobalState,
}

impl GlobalState {
  pub fn new() -> Self {
    Self {
      interner: Interner::new(),
      globals: HashSet::new(),
      definitions: HashMap::new(),
      declared_globals: HashSet::new(),
      needs_arduino: false,
    }
  }
}

impl VM {
  pub fn new() -> Self {
    Self {
      frames: Vec::new(),
      stack: Vec::new(),
      locals: Vec::new(),
      globals: HashMap::new(),
      pin_modes: [PinMode::Input; PIN_COUNT],
      state: GlobalState::new(),
    }
  }
}
