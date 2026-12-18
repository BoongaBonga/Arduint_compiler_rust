mod cmd_line_flags;
mod compiler;
mod error_handling;
mod lsp;

use std::{env, fs, process::ExitCode};

use crate::cmd_line_flags::*;
use crate::compiler::scanner::{ScanOutput, Scanner};
use crate::compiler::vm::VM;
use crate::error_handling::{ArduintErr, ErrorKind, exit_with_error, print_cli_errors};
use crate::lsp::start_lsp;

fn main() -> ExitCode {
  let args: env::Args = env::args();
  if let Err(err) = get_cmd_flags(args) {
    return exit_with_error(&err);
  }

  let Some(cmd_flags) = CMD_FLAGS.get() else {
    let err = ArduintErr::new(ErrorKind::Cli, "Command-line arguments were not initialized.", None);
    return exit_with_error(&err);
  };

  // If we're in LSP mode, we start up LSP and we're happy
  if cmd_flags.lsp_mode {
    start_lsp();
    return ExitCode::SUCCESS;
  }

  // If we're in CLI mode, check if a source was given.
  match cmd_flags.path.as_deref() {
    None => {
      // Run in REPL mode, without a source file
      run_repl()
    }
    Some(path) => {
      // Run from source file
      run_file(path)
    }
  }
}

fn run_file(path: &str) -> ExitCode {
  let source = match fs::read_to_string(path) {
    Ok(source) => source,
    Err(error) => {
      let err =
        ArduintErr::new(ErrorKind::Cli, format!("Could not read '{}': {error}", path), None);
      return exit_with_error(&err);
    }
  };

  let output: ScanOutput = process_source(&source);

  if output.errors.is_empty() {
    ExitCode::SUCCESS
  } else {
    print_cli_errors(&output.errors);
    ExitCode::FAILURE
  }
}

fn run_repl() -> ExitCode {
  ExitCode::SUCCESS
}

pub(crate) fn process_source(source: &str) -> ScanOutput {
  let mut vm: VM = VM::new();
  let mut scanner: Scanner = Scanner::new(&mut vm.state, source);
  scanner.scan()
}
