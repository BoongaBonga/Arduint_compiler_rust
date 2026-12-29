use crate::{
  compiler::{
    //chunk::Chunk,
    //object::ObjFunction,
    parser::{ParseOutput, Parser},
    scanner::{ScanOutput, Scanner},
    vm::VM,
  },
  error_handling::ArduintErr,
};

pub fn compile(vm: &mut VM, source: &str) -> Result<(), Vec<ArduintErr>> {
  let mut errors: Vec<ArduintErr> = Vec::new();

  // First scan the source and create a token vector
  let scanner: Scanner = Scanner::new(&mut vm.state, source);
  let result: ScanOutput = scanner.scan();

  // Push errors
  errors.extend(result.errors);

  let parser: Parser = Parser::new(&mut vm.state, result.tokens);
  let result: ParseOutput = parser.parse();

  // Push errors
  errors.extend(result.errors);

  if errors.is_empty() { Ok(()) } else { Err(errors) }
}
