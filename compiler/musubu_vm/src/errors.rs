#[derive(Debug)]
pub enum VMError {
    InvalidOperand,
    StackOverflow,
    InstructionLimitExceeded,
    ArraySizeLimitExceeded,
    DivisionByZero,
    ArithmeticOverflow,
    IllegalFunctionCall,
    ArgumentCountMismatch,
    ArgumentTypeMismatch,
    InvalidDestinationAddressException,
    IndexOutOfBounds,

    UnreachableIndexOutOfBounds,
}
