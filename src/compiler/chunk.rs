use num_enum::{IntoPrimitive, TryFromPrimitive};
use std::{fmt::Write, u32, writeln};

use crate::compiler::object::Interner;

use super::value::Value;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, TryFromPrimitive, IntoPrimitive)]
pub enum OpCode {
  Return, // Return from current function
  Call,   // Call a function
  NoOp,   // Do nothing

  Constant8,    // Push a constant on the stack (u8)
  Constant16,   // Push a constant on the stack (u16)
  Push1,        // Pushes 1 on the stack
  Null,         // Pushes null on the stack
  Clone,        // Duplicates the value on top of the stack
  DefineGlobal, // Define a global (constant index u8) (nopop)
  GetGlobal,    // Push global val on stack (u8)
  SetGlobal,    // Set a global (u8) (nopop)
  GetLocal,     // Push a local value (offset u8) on the stack
  SetLocal,     // Set a value to a local with index u8 (nopop)
  Print,        // Print stacktop wo popping to console

  JumpIfFalse, // Jump if stackTop = false without popping (u16, fw)
  JumpIfTrue,  // Jump if stackTop = true without popping (u16, fw)
  Jump,        // Jump forward u16 offset
  Loop,        // Jump backward u16 offset

  Assign, // Unused i think

  Pop,         // Pop value off of stack
  ConvertType, // Convert stacktop to given type (u8: ConversionType)

  Add,      // Add top two stack slots and push to stack
  Subtract, // Same but sub
  Multiply, // "
  Divide,   // "
  Modulo,   // "
  Negate,   // Negate top of stack
  Power,    // do lowest stackslot to the power of stacktop and push
  And,      // Bitwise and
  Not,      // Not stacktop
  Or,       // Bitwise or
  Xor,      // xor

  Equals, // pushes true if top two slots are equal (pops both)
  Case,   // pushes true if top two slots are equal (pops only one)
  NotEquals,
  Greater,
  GreaterOrEqual,
  Less,
  LessOrEqual,
  AndAnd,
  OrOr,

  // Arduino functions
  Setpin,      // Sets pin (a) to value (b) on the stack
  DelayMicros, // Delays execution for (a) µs
  DelayMs,     // Delays execution for (a) ms
  DelayS,      // Delays execution for (a) s
  DelayM,      // Delays execution for (a) m
  DelayH,      // Delays execution for (a) h

  Unknown = u8::MAX - 1, // For any unknown opCodes
  Error = u8::MAX,       // Skip
}

#[derive(Debug, Clone)]
pub struct Chunk {
  pub constants: Vec<Value>,
  pub bytecode: Vec<u8>,
  pub lines: Vec<u32>,
}

fn simple_instruction(s: &mut String, name: &str, offset: usize) -> usize {
  let _ = writeln!(s, "{name}");
  offset + 1
}
fn constant_instruction(
  s: &mut String,
  name: &str,
  is16b: bool,
  interner: &Interner,
  chunk: &Chunk,
  offset: usize,
) -> usize {
  let constant = if is16b {
    let const_l = chunk.bytecode[offset + 1];
    let const_h = chunk.bytecode[offset + 2];
    ((const_l as usize) << 8) | (const_h as usize)
  } else {
    chunk.bytecode[offset + 1] as usize
  };

  let _ = write!(s, "{:16} {:4} ", name, constant);
  let value = &chunk.constants[constant];
  let _ = writeln!(s, "{}", value.fmt(interner));
  offset + 2 + (is16b as usize)
}

fn byte_instruction(s: &mut String, name: &str, chunk: &Chunk, offset: usize) -> usize {
  let slot = chunk.bytecode[offset + 1];
  let _ = writeln!(s, "{:16} {:4}", name, slot);
  offset + 2
}

fn jump_instruction(
  s: &mut String,
  name: &str,
  sign: isize,
  chunk: &Chunk,
  offset: usize,
) -> usize {
  let mut jump = (chunk.bytecode[offset + 1] as isize) << 8;
  jump |= chunk.bytecode[offset + 2] as isize;
  let _ = writeln!(s, "{:16} {:4} -> {:<4}", name, offset, offset as isize + 3 + sign * jump);
  offset + 3
}

fn convert_instruction(s: &mut String, chunk: &Chunk, offset: usize) -> usize {
  let conversion = chunk.bytecode[offset + 1];
  let target = match conversion {
    1 => "NULL",
    2 => "BOOL",
    3 => "NUMBER",
    4 => "STRING",
    5 => "FUNCTION",
    _ => "Unknown conversion target",
  };
  let _ = writeln!(s, "{:16} {:4} -> {}", "OP_CONVERT_TYPE", conversion, target);
  offset + 2
}

impl Chunk {
  pub fn print(&self, i: &Interner) -> String {
    let mut offset = 0;
    let mut last_line = u32::MAX;
    let mut s = String::new();

    while offset < self.bytecode.len() {
      let line = self.lines[offset];
      if line != last_line {
        last_line = line;
        let _ = write!(s, "{:4} {:4} ", line, offset);
      } else {
        last_line = line;
        let _ = write!(s, "   | {:4} ", offset);
      }

      let instruction = match self.bytecode[offset].try_into() {
        Err(_) => OpCode::Unknown,
        Ok(i) => i,
      };

      offset = match instruction {
        OpCode::Return => simple_instruction(&mut s, "OP_RETURN", offset),
        OpCode::Error => simple_instruction(&mut s, "OP_ERROR", offset),
        OpCode::Unknown => simple_instruction(&mut s, "OP_UNKNOWN_OP", offset),
        OpCode::NoOp => simple_instruction(&mut s, "OP_NOP", offset),

        OpCode::Constant8 => constant_instruction(&mut s, "OP_CONSTANT_8", false, i, self, offset),
        OpCode::Constant16 => constant_instruction(&mut s, "OP_CONSTANT_16", true, i, self, offset),

        OpCode::Push1 => simple_instruction(&mut s, "OP_PUSH_1", offset),
        OpCode::Null => simple_instruction(&mut s, "OP_PUSH_NULL", offset),
        OpCode::Clone => simple_instruction(&mut s, "OP_CLONE", offset),

        OpCode::DefineGlobal => {
          constant_instruction(&mut s, "OP_DEFINE_GLOBAL", false, i, self, offset)
        }
        OpCode::GetGlobal => constant_instruction(&mut s, "OP_GET_GLOBAL", false, i, self, offset),
        OpCode::SetGlobal => constant_instruction(&mut s, "OP_SET_GLOBAL", false, i, self, offset),
        OpCode::GetLocal => byte_instruction(&mut s, "OP_GET_LOCAL", self, offset),
        OpCode::SetLocal => byte_instruction(&mut s, "OP_SET_LOCAL", self, offset),

        OpCode::Print => simple_instruction(&mut s, "OP_PRINT", offset),
        OpCode::Call => byte_instruction(&mut s, "OP_CALL", self, offset),

        OpCode::Jump => jump_instruction(&mut s, "OP_JUMP", 1, self, offset),
        OpCode::JumpIfFalse => jump_instruction(&mut s, "OP_JUMP_IF_FALSE", 1, self, offset),
        OpCode::JumpIfTrue => jump_instruction(&mut s, "OP_JUMP_IF_TRUE", 1, self, offset),
        OpCode::Loop => jump_instruction(&mut s, "OP_LOOP", -1, self, offset),

        OpCode::Assign => simple_instruction(&mut s, "OP_ASSIGN", offset),
        OpCode::Pop => simple_instruction(&mut s, "OP_POP", offset),
        OpCode::ConvertType => convert_instruction(&mut s, self, offset),

        OpCode::Add => simple_instruction(&mut s, "OP_ADD", offset),
        OpCode::Subtract => simple_instruction(&mut s, "OP_SUBTRACT", offset),
        OpCode::Multiply => simple_instruction(&mut s, "OP_MULTIPLY", offset),
        OpCode::Divide => simple_instruction(&mut s, "OP_DIVIDE", offset),
        OpCode::Modulo => simple_instruction(&mut s, "OP_MODULO", offset),
        OpCode::Power => simple_instruction(&mut s, "OP_POWER", offset),
        OpCode::Negate => simple_instruction(&mut s, "OP_NEGATE", offset),
        OpCode::Not => simple_instruction(&mut s, "OP_NOT", offset),
        OpCode::And => simple_instruction(&mut s, "OP_AND", offset),
        OpCode::Or => simple_instruction(&mut s, "OP_OR", offset),
        OpCode::Xor => simple_instruction(&mut s, "OP_XOR", offset),

        OpCode::Equals => simple_instruction(&mut s, "OP_EQUALS", offset),
        OpCode::Case => simple_instruction(&mut s, "OP_CASE", offset),
        OpCode::NotEquals => simple_instruction(&mut s, "OP_NOT_EQUALS", offset),
        OpCode::Greater => simple_instruction(&mut s, "OP_GREATER", offset),
        OpCode::GreaterOrEqual => simple_instruction(&mut s, "OP_GREATER_OR_EQUAL", offset),
        OpCode::Less => simple_instruction(&mut s, "OP_LESS", offset),
        OpCode::LessOrEqual => simple_instruction(&mut s, "OP_LESS_OR_EQUAL", offset),
        OpCode::AndAnd => simple_instruction(&mut s, "OP_AND_AND", offset),
        OpCode::OrOr => simple_instruction(&mut s, "OP_OR_OR", offset),
        OpCode::Setpin => simple_instruction(&mut s, "OP_SETPIN", offset),
        OpCode::DelayMicros => simple_instruction(&mut s, "OP_DELAY_MICROS", offset),
        OpCode::DelayMs => simple_instruction(&mut s, "OP_DELAY_MS", offset),
        OpCode::DelayS => simple_instruction(&mut s, "OP_DELAY_S", offset),
        OpCode::DelayM => simple_instruction(&mut s, "OP_DELAY_M", offset),
        OpCode::DelayH => simple_instruction(&mut s, "OP_DELAY_H", offset),
      };
    }
    s
  }
}

impl Chunk {
  pub fn new() -> Self {
    Self { constants: Vec::new(), bytecode: Vec::new(), lines: Vec::new() }
  }

  pub fn write_op(&mut self, opcode: OpCode, line: u32) {
    self.write_byte(opcode as u8, line);
  }

  pub fn write_byte(&mut self, byte: u8, line: u32) {
    self.bytecode.push(byte);
    self.lines.push(line);
  }

  pub fn write_constant(&mut self, constant: Value) -> usize {
    self.constants.push(constant);
    self.constants.len() - 1
  }
}

#[cfg(test)]
mod tests {
  use super::Chunk;
  use crate::compiler::value::Value;

  #[test]
  fn write_constant_returns_zero_based_index() {
    let mut chunk = Chunk::new();

    assert_eq!(chunk.write_constant(Value::Null), 0);
    assert_eq!(chunk.write_constant(Value::Null), 1);
  }
}
