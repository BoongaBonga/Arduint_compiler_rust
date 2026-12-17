use super::value::Value;

pub enum OpCode {
  OpReturn, // Return from current function
  OpCall,   // Call a function
  OpNoOp,   // Do nothing

  OpConstant8,    // Push a constant on the stack (u8)
  OpConstant16,   // Push a constant on the stack (u16)
  OpPush1,        // Pushes 1 on the stack
  OpNull,         // Pushes null on the stack
  OpClone,        // Duplicates the value on top of the stack
  OpDefineGlobal, // Define a global (constant index u8)
  OpGetGlobal,    // Push global val on stack (u8)
  OpSetGlobal,    // Set a global (u8)
  OpGetLocal,     // Push a local value (offset u8) on the stack
  OpSetLocal,     // Set a value to a local with index u8 (nopop)
  OpPrint,        // Print stacktop wo popping to console

  OpJumpIfFalse, // Jump if stackTop = false without popping (u16, fw)
  OpJump,        // Jump forward u16 offset
  OpLoop,        // Jump backward u16 offset

  OpAssign, // Unused i think

  OpPop,         // Pop value off of stack
  OpConvertType, // Convert stacktop to given type (u8: ConversionType)

  OpAdd,      // Add top two stack slots and push to stack
  OpSubtract, // Same but sub
  OpMultiply, // "
  OpDivide,   // "
  OpModulo,   // "
  OpNegate,   // Negate top of stack
  OpPower,    // do lowest stackslot to the power of stacktop and push
  OpAnd,      // Bitwise and
  OpNot,      // Not stacktop
  OpOr,       // Bitwise or
  OpXor,      // xor

  OpEquals, // pushes true if top two slots are equal (pops both)
  OpCase,   // pushes true if top two slots are equal (pops only one)
  OpNotEquals,
  OpGreater,
  OpGreaterOrEqual,
  OpLess,
  OpLessOrEqual,
  OpAndAnd,
  OpOrOr,

  // Arduino functions
  OpSetpin,      // Sets pin (a) to value (b) on the stack
  OpDelayMicros, // Delays execution for (a) µs
  OpDelayMs,     // Delays execution for (a) ms
  OpDelayS,      // Delays execution for (a) s
  OpDelayM,      // Delays execution for (a) m
  OpDelayH,      // Delays execution for (a) h

  OpError, // Skip
}

pub struct Chunk {
  pub constants: Vec<Value>,
  pub bytecode: Vec<OpCode>,
  pub lines: Vec<u32>,
}
