use std::println;

use crate::{
  compiler::{
    chunk::Chunk,
    object::ObjFunction,
    parser::{ParseOutput, Parser},
    scanner::{ScanOutput, Scanner},
    vm::VM,
  },
  error_handling::ArduintErr,
};

pub fn compile(vm: &mut VM, source: &str) -> Result<(), Vec<ArduintErr>> {
  // First scan the source and create a token vector
  let mut scanner: Scanner = Scanner::new(&mut vm.state, source);
  let result: ScanOutput = scanner.scan();

  let mut parser: Parser = Parser::new(&mut vm.state, result.tokens);
  let result: ParseOutput = parser.parse();

  if result.errors.is_empty() { Ok(()) } else { Err(result.errors) }
}
