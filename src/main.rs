mod cmd_line_flags;
mod compiler;
mod error_handling;
mod lsp;

use std::{env, fs, process::ExitCode};

use crate::cmd_line_flags::*;
use crate::compiler::scanner::{ScanOutput, Scanner};
use crate::compiler::token::TokenKind;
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

  if cmd_flags.lsp_mode {
    start_lsp();
    return ExitCode::SUCCESS;
  }

  let Some(path) = cmd_flags.path.as_deref() else {
    let err = ArduintErr::new(ErrorKind::Cli, "Expected a source file path.", None);
    return exit_with_error(&err);
  };

  let source = match fs::read_to_string(path) {
    Ok(source) => source,
    Err(error) => {
      let err =
        ArduintErr::new(ErrorKind::Cli, format!("Could not read '{}': {error}", path), None);
      return exit_with_error(&err);
    }
  };

  let output: ScanOutput = process_source(&source);
  if cmd_flags.debug_scanner {
    for token in &output.tokens {
      print!("[{}", token.print());
      if token.kind == TokenKind::Newline {
        print!("]\n");
      } else {
        print!("] ");
      }
    }
  }

  if output.errors.is_empty() {
    ExitCode::SUCCESS
  } else {
    print_cli_errors(&output.errors);
    ExitCode::FAILURE
  }
}

pub(crate) fn process_source(source: &str) -> ScanOutput {
  let mut scanner: Scanner = Scanner::new(source);
  scanner.scan()
}
