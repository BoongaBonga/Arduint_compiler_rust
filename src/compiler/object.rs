use crate::error_handling::ArduintErr;

use super::chunk::Chunk;
use super::value::Value;
use super::vm::VM;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Symbol(u32);

#[derive(Default)]
pub struct Interner {
  map: HashMap<Rc<str>, Symbol>,
  strings: Vec<Rc<str>>,
}

impl Interner {
  pub fn new() -> Self {
    Self { map: HashMap::new(), strings: Vec::new() }
  }

  pub fn intern(&mut self, s: &str) -> Symbol {
    if let Some(&sym) = self.map.get(s) {
      return sym;
    }
    let sym: Symbol = Symbol(self.strings.len() as u32);
    let shared: Rc<str> = Rc::from(s); // Allocates string bytes ONCE
    self.map.insert(Rc::clone(&shared), sym); // Only increments refcount
    self.strings.push(shared);
    sym
  }

  pub fn resolve(&self, sym: Symbol) -> &str {
    &self.strings[sym.0 as usize]
  }
}

#[derive(Debug, Clone)]
pub struct ObjFunction {
  pub arity: u32,
  pub chunk: Chunk,
  pub name: Symbol,
}

pub type NativeFn = fn(&mut VM, &[Value]) -> Result<Value, ArduintErr>;

#[derive(Debug, Clone)]
pub struct ObjNative {
  pub arity: u32,
  pub function: NativeFn,
}

impl ObjFunction {
  pub fn new(name: Symbol, arity: u32) -> Self {
    Self { arity, chunk: Chunk::new(), name }
  }
}
