use super::{
  chunk::Chunk,
  object::{ObjFunction, ObjNative, Symbol},
};
use std::rc::Rc;

#[derive(Debug, Clone)]
pub enum Value {
  Null,
  Bool(bool),
  Number(f64),
  String(Symbol),
  Function(Rc<ObjFunction>),
  Native(Rc<ObjNative>),
}
