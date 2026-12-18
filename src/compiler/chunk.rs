use super::value::Value;

#[repr(u8)]
pub enum OpCode {
  Return, // Return from current function
  Call,   // Call a function
  NoOp,   // Do nothing

  Constant8,    // Push a constant on the stack (u8)
  Constant16,   // Push a constant on the stack (u16)
  Push1,        // Pushes 1 on the stack
  Null,         // Pushes null on the stack
  Clone,        // Duplicates the value on top of the stack
  DefineGlobal, // Define a global (constant index u8)
  GetGlobal,    // Push global val on stack (u8)
  SetGlobal,    // Set a global (u8)
  GetLocal,     // Push a local value (offset u8) on the stack
  SetLocal,     // Set a value to a local with index u8 (nopop)
  Print,        // Print stacktop wo popping to console

  JumpIfFalse, // Jump if stackTop = false without popping (u16, fw)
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

  Error = u8::MAX, // Skip
}

#[derive(Debug, Clone)]
pub struct Chunk {
  pub constants: Vec<Value>,
  pub bytecode: Vec<u8>,
  pub lines: Vec<u32>,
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
}
