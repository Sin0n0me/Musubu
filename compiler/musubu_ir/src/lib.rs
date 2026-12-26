#![no_std]

extern crate alloc;

mod validation;
pub use validation::InvalidIR;

use alloc::vec::Vec;
use musubu_primitive::*;

#[derive(Debug, Clone)]
pub struct CompiledFunction {
    pub code: Vec<Instruction>,
    /// Optional half-open source byte range for each instruction. Empty for host IR.
    pub source_ranges: Vec<Option<(usize, usize)>>,
    pub registers: usize,
    pub parameters: Vec<PrimitiveType>,
    pub return_type: PrimitiveType,
}

#[derive(Debug, Clone, Copy)]
pub struct Register(pub usize);

#[derive(Debug, Clone)]
pub enum Instruction {
    LoadIndex {
        dst: Register,
        parent: Register,
        index: Register,
    },
    StoreIndex {
        target: Register,
        path: Vec<Register>,
        value: Register,
    },
    MakeEnum {
        dst: Register,
        variant: usize,
        fields: Vec<Register>,
        enum_type: PrimitiveType,
    },
    IsVariant {
        dst: Register,
        value: Register,
        variant: usize,
    },
    Unreachable,
    MakeStruct {
        dst: Register,
        fields: Vec<Register>,
        struct_type: PrimitiveType,
    },
    LoadField {
        dst: Register,
        parent: Register,
        index: usize,
    },
    StoreField {
        target: Register,
        path: Vec<usize>,
        value: Register,
    },
    MakeArray {
        dst: Register,
        elements: Vec<Register>,
        element_type: PrimitiveType,
    },
    RepeatArray {
        dst: Register,
        value: Register,
        count: u32,
    },
    MakeRange {
        dst: Register,
        start: Register,
        end: Register,
        inclusive: bool,
    },
    IterInit {
        iterator: Register,
        iterable: Register,
    },
    IterDrop {
        iterator: Register,
    },
    IterNext {
        iterator: Register,
        dst: Register,
        exhausted: usize,
    },
    LoadConst {
        dst: Register,
        value: Value,
    },

    // 代入
    Move {
        dst: Register,
        src: Register,
    },

    // 二項演算
    Unary {
        dst: Register,
        op: UnaryOperator,
        operand: Register,
    },
    BinOp {
        dst: Register,
        op: BinaryOperator,
        lhs: Register,
        rhs: Register,
    },

    // 比較
    Cmp {
        dst: Register,
        op: ComparisonOperator,
        lhs: Register,
        rhs: Register,
    },

    // 分岐
    JumpIfFalse {
        cond: Register,
        target: usize,
    },

    Jump {
        target: usize,
    },

    // 関数呼び出し
    Call {
        dst: Option<Register>,
        func: usize,
        args: Vec<Register>,
    },

    // return
    Return {
        value: Option<Register>,
    },
}
