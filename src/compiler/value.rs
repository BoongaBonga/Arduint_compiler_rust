use super::{
  chunk::Chunk,
  object::{ObjFunction, ObjNative, Symbol},
};
use std::rc::Rc;

pub enum Value {
  Null,
  Bool(bool),
  Number(f32),
  String(Symbol),
  Function(Rc<ObjFunction>),
  Native(Rc<ObjNative>),
}
