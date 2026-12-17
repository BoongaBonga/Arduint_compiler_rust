use std::collections::HashMap;
use std::rc::Rc;

use super::{object::*, token::*, value::Value};

pub enum ConversionType {
  Number,
  String,
  Bool,
  Function,
  Native,
  Error,
}

pub enum InterpretResult {
  Ok,
  CompileError,
  RuntimeError,
}

pub enum PinMode {
  Input,
  Output,
}

const PIN_COUNT: usize = 20;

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

pub struct PinPosition {
  pub port: u8,
  pub index: u8,
}

/// The callframe's function & slots live as long as the VM does
pub struct CallFrame {
  pub function: Rc<ObjFunction>,
  pub ip: usize,
  pub base_slot: usize,
}

pub struct VM {
  pub frames: Vec<CallFrame>,
  pub stack: Vec<Value>,

  pub locals: Vec<Value>,
  pub globals: HashMap<String, Value>,

  pub interner: Interner,

  pub definitions: HashMap<String, Vec<Token>>,

  pub pin_modes: [PinMode; PIN_COUNT],
  pub needs_arduino: bool,
}
