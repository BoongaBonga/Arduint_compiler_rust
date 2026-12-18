use std::todo;

use crate::{
  compiler::{
    chunk::Chunk,
    object::ObjFunction,
    scanner::{ScanOutput, Scanner},
    vm::VM,
  },
  error_handling::ArduintErr,
};

pub fn compile(vm: &mut VM, source: &str) -> Result<ObjFunction, ArduintErr> {
  // First scan the source and create a token vector
  let mut scanner: Scanner = Scanner::new(&mut vm.state, source);
  let result: ScanOutput = scanner.scan();

  // Report errors, but try parsing anyways

  todo!()
}
