use std::env::Args;
use std::sync::OnceLock;
use std::{collections::HashMap, format};

use crate::error_handling::{ArduintErr, ErrorKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompilerMode {
  Run,
  Lex,
  Unset,
}

pub struct CmdFlags {
  pub debug_scanner: bool,
  pub debug_parser: bool,
  pub debug_vm: bool,
  pub lsp_mode: bool,
  pub path: Option<String>,
  pub com_port: Option<String>,
  pub mode: CompilerMode,
}

impl CmdFlags {
  fn new() -> Self {
    Self {
      debug_scanner: false,
      debug_parser: false,
      debug_vm: false,
      lsp_mode: false,
      path: None,
      com_port: None,
      mode: CompilerMode::Unset,
    }
  }
}

pub static CMD_FLAGS: OnceLock<CmdFlags> = OnceLock::new();

fn enable_lsp(flags: &mut CmdFlags, _: String, _: &mut Args) -> Result<(), ArduintErr> {
  if flags.debug_vm | flags.debug_parser | flags.debug_scanner {
    return Err(ArduintErr::new(
      ErrorKind::Cli,
      "It is not allowed to enable both LSP mode and have debug printing.",
      None,
    ));
  }
  flags.lsp_mode = true;
  Ok(())
}
fn enable_ds(flags: &mut CmdFlags, _: String, _: &mut Args) -> Result<(), ArduintErr> {
  if flags.lsp_mode {
    return Err(ArduintErr::new(
      ErrorKind::Cli,
      "Cannot have debug printing whilst in LSP mode.",
      None,
    ));
  }
  flags.debug_scanner = true;
  Ok(())
}
fn enable_dp(flags: &mut CmdFlags, _: String, _: &mut Args) -> Result<(), ArduintErr> {
  if flags.lsp_mode {
    return Err(ArduintErr::new(
      ErrorKind::Cli,
      "Cannot have debug printing whilst in LSP mode.",
      None,
    ));
  }
  flags.debug_parser = true;
  Ok(())
}
fn enable_dv(flags: &mut CmdFlags, _: String, _: &mut Args) -> Result<(), ArduintErr> {
  if flags.lsp_mode {
    return Err(ArduintErr::new(
      ErrorKind::Cli,
      "Cannot have debug printing whilst in LSP mode.",
      None,
    ));
  }
  flags.debug_vm = true;
  Ok(())
}
fn set_path(flags: &mut CmdFlags, arg: String, _: &mut Args) -> Result<(), ArduintErr> {
  flags.path = Some(arg);
  Ok(())
}
fn set_com_port(flags: &mut CmdFlags, _: String, args: &mut Args) -> Result<(), ArduintErr> {
  match args.next() {
    None => Err(ArduintErr::new(ErrorKind::Cli, "Expected com port 'COMx' after '-p'.", None)),
    Some(port) => {
      flags.com_port = Some(port);
      Ok(())
    }
  }
}

type ArgHandler = fn(&mut CmdFlags, String, &mut Args) -> Result<(), ArduintErr>;

/// Takes the arguments given on the command line and puts them into the global CMD_FLAGS struct.
pub fn get_cmd_flags(mut args: Args) -> Result<(), ArduintErr> {
  let mut flags: CmdFlags = CmdFlags::new();

  // Make a map of the arguments mapped to functions setting them on flags
  let flag_map: HashMap<String, ArgHandler> = HashMap::from([
    ("-lsp".into(), enable_lsp as ArgHandler),
    ("-ds".into(), enable_ds as ArgHandler),
    ("-dp".into(), enable_dp as ArgHandler),
    ("-dv".into(), enable_dv as ArgHandler),
    ("-p".into(), set_com_port as ArgHandler),
  ]);

  // Loop through the argument list, setting the appropriate flags
  args.next();
  while let Some(arg) = args.next() {
    // Set the file name
    if !arg.starts_with("-") {
      if flags.mode == CompilerMode::Unset && arg == String::from("run") {
        flags.mode = CompilerMode::Run;
        continue;
      } else if flags.mode == CompilerMode::Unset && arg == String::from("lex") {
        flags.mode = CompilerMode::Lex;
        continue;
      }
      set_path(&mut flags, arg, &mut args)?;
      continue;
    }

    let enabler = flag_map.get(&arg);

    match enabler {
      None => {
        return Err(ArduintErr::new(ErrorKind::Cli, format!("Unknown argument: '{}'.", arg), None));
      }
      Some(fun) => fun(&mut flags, arg, &mut args)?,
    }
  }

  // Catch any errors in the command
  if flags.mode == CompilerMode::Unset {
    return Err(ArduintErr::new(
      ErrorKind::Cli,
      "Must run compiler in either 'run' mode or 'lex' mode.",
      None,
    ));
  }
  if flags.lsp_mode && flags.mode == CompilerMode::Run {
    return Err(ArduintErr::new(ErrorKind::Cli, "Cannot run programs in lsp mode.", None));
  }

  // Finally, initialise the CMD_FLAGS struct
  CMD_FLAGS.set(flags).map_err(|_| {
    ArduintErr::new(ErrorKind::Cli, "Command-line arguments have already been initialized.", None)
  })?;
  Ok(())
}
