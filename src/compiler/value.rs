use crate::compiler::object::Interner;

use super::{
  chunk::Chunk,
  object::{ObjFunction, ObjNative, Symbol},
};
use std::{fmt::Display, format, rc::Rc};

#[derive(Debug, Clone)]
pub enum Value {
  Null,
  Bool(bool),
  Number(f64),
  String(Symbol),
  Function(Rc<ObjFunction>),
  Native(Rc<ObjNative>),
}

impl Value {
  pub fn fmt(&self, i: &Interner) -> String {
    match self {
      Value::Null => "Null".to_string(),
      Value::Bool(b) => format!("{b}"),
      Value::Number(n) => format!("{n}"),
      Value::String(s) => i.resolve(*s).to_string(),
      Value::Function(f) => i.resolve(f.name).to_string(),
      Value::Native(_) => "<native fn>".to_string(),
    }
  }
}
