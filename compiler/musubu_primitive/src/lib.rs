#![no_std]

extern crate alloc;

mod enumeration;
mod matrix;
mod numeric;
#[cfg(test)]
mod tests;
mod vector;
pub use enumeration::{EnumVariant, EnumVariantKind};
pub use matrix::matrix_result_type;
pub use numeric::{Float, Integer};

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::ops::Mul;
use core::str::Chars;
use nalgebra::{Matrix3, Matrix4, Vector3, Vector4};

pub const BYTE_BIT_WIDTH: u32 = 8;
type ByteCount = u8;
type SizeCount = u32;

pub trait ToPrimitiveType {
    fn to_type(&self) -> PrimitiveType;
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PrimitiveType {
    Tuple {
        elements: Vec<PrimitiveType>,
    },
    NamedEnum {
        name: String,
        variants: Vec<EnumVariant>,
    },
    NamedStruct {
        name: String,
        fields: Vec<(String, PrimitiveType)>,
    },
    Unit, // void
    Boolean,
    Integer {
        signed: bool,
        byte: ByteCount,
    },
    Float {
        byte: ByteCount,
    },
    Struct {
        elements: Vec<PrimitiveType>,
    },
    /*
    Union {
        max_size: SizeCount,
        elements: Vec<PrimitiveType>,
    },
    * */
    Enumeration {
        variants: Vec<PrimitiveType>,
    },
    Range {
        type_kind: Box<PrimitiveType>,
    },
    Array {
        type_kind: Box<PrimitiveType>,
        size: SizeCount,
    },
    Pointer {
        point: Box<PrimitiveType>,
    },
    Function {
        return_type: Box<PrimitiveType>,
        arguments: Vec<PrimitiveType>,
    },
    Vector {
        type_kind: Box<PrimitiveType>,
        dimension: SizeCount,
    },
    Matrix {
        type_kind: Box<PrimitiveType>,
        rows: SizeCount,
        columns: SizeCount,
    },
}

impl PrimitiveType {
    pub fn default_integer() -> Self {
        Self::Integer {
            signed: true,
            byte: 4,
        }
    }

    pub fn default_float() -> Self {
        Self::Float { byte: 4 }
    }

    pub fn is_scalar_type(&self) -> bool {
        matches!(self, Self::Integer { .. } | Self::Float { .. })
    }

    pub fn is_unit(&self) -> bool {
        matches!(self, Self::Unit)
    }

    pub fn is_integer(&self) -> bool {
        matches!(self, Self::Integer { .. })
    }

    pub fn is_float(&self) -> bool {
        matches!(self, Self::Float { .. })
    }

    pub fn is_boolean(&self) -> bool {
        matches!(self, Self::Boolean)
    }

    pub fn is_function(&self) -> bool {
        matches!(self, Self::Function { .. })
    }

    pub fn is_struct(&self) -> bool {
        matches!(self, Self::Struct { .. } | Self::NamedStruct { .. })
    }

    pub fn is_array(&self) -> bool {
        matches!(self, Self::Array { .. })
    }

    pub fn is_pointer(&self) -> bool {
        matches!(self, Self::Pointer { .. })
    }

    pub fn is_valid(&self) -> bool {
        match self {
            Self::NamedEnum { variants, .. } => variants
                .iter()
                .all(|v| v.fields.iter().all(|(_, ty)| ty.is_valid())),
            Self::NamedStruct { fields, .. } => fields.iter().all(|(_, ty)| ty.is_valid()),
            Self::Unit | Self::Boolean => true,
            Self::Integer { byte, .. } | Self::Float { byte } => *byte > 0,
            Self::Struct { elements } | Self::Tuple { elements } => {
                for element in elements {
                    if !element.is_valid() {
                        return false;
                    }
                }
                true
            }
            Self::Enumeration { variants } => {
                for variant in variants {
                    if !variant.is_valid() {
                        return false;
                    }
                }
                true
            }
            Self::Range { type_kind } => type_kind.is_integer(),
            Self::Array { type_kind, size } => {
                if !type_kind.is_valid() {
                    return false;
                }
                *size > 0
            }
            Self::Pointer { point } => point.is_valid(),
            Self::Function {
                return_type,
                arguments,
            } => {
                if !return_type.is_valid() {
                    return false;
                }
                for arg in arguments {
                    if !arg.is_valid() {
                        return false;
                    }
                }
                true
            }
            Self::Vector {
                type_kind,
                dimension,
            } => type_kind.is_scalar_type() && type_kind.is_valid() && *dimension > 0,
            Self::Matrix {
                type_kind,
                rows,
                columns,
            } => type_kind.is_valid() && type_kind.is_scalar_type() && *rows > 0 && *columns > 0,
        }
    }

    pub fn from(name: &str) -> Option<Self> {
        Self::parse_scalar(name)
            .or_else(|| Self::parse_vec(name.strip_prefix("vec")?))
            .or_else(|| Self::parse_matrix(name.strip_prefix("mat")?))
    }

    // A vector or matrix suffix cannot itself be a composite type.
    fn parse_scalar(name: &str) -> Option<Self> {
        if name == "bool" {
            return Some(Self::Boolean);
        }
        if let Some(postfix) = name.strip_prefix("i") {
            let mut chars = postfix.chars();
            let bit_width = Self::parse_number(&mut chars)?;
            if !chars.as_str().is_empty() {
                return None;
            }
            let byte = Self::get_byte(bit_width)?;
            return Some(Self::Integer { signed: true, byte });
        }

        if let Some(postfix) = name.strip_prefix("u") {
            let mut chars = postfix.chars();
            let bit_width = Self::parse_number(&mut chars)?;
            if !chars.as_str().is_empty() {
                return None;
            }
            let byte = Self::get_byte(bit_width)?;
            return Some(Self::Integer {
                signed: false,
                byte,
            });
        }

        if let Some(postfix) = name.strip_prefix("f") {
            let mut chars = postfix.chars();
            let bit_width = Self::parse_number(&mut chars)?;
            if !chars.as_str().is_empty() {
                return None;
            }
            let byte = Self::get_byte(bit_width)?;
            return Some(Self::Float { byte });
        }

        None
    }

    // vec2i16, vec3, vec4f32
    fn parse_vec(postfix: &str) -> Option<Self> {
        let mut chars = postfix.chars();
        let dimension = Self::parse_number(&mut chars)?;
        if dimension == 0 {
            return None;
        }

        // 型指定がなければf32として扱う
        let spec_ty = chars.as_str();
        if spec_ty.is_empty() {
            return Some(Self::Vector {
                dimension,
                type_kind: Box::new(PrimitiveType::default_float()),
            });
        }

        // 内部の型
        let ty = Self::parse_scalar(spec_ty)?;
        if !matches!(
            ty,
            Self::Integer {
                byte: 1 | 2 | 4 | 8,
                ..
            } | Self::Float { byte: 4 | 8 }
        ) {
            return None;
        }

        Some(Self::Vector {
            dimension,
            type_kind: Box::new(ty),
        })
    }

    // 最初は列を表し次に行を表す
    // mat3x3, mat4x3f32, mat4x4i32
    fn parse_matrix(postfix: &str) -> Option<Self> {
        let mut chars = postfix.chars();

        let columns = Self::parse_number(&mut chars)?;
        if !matches!(chars.next(), Some('x')) {
            return None;
        }
        let rows = Self::parse_number(&mut chars)?;
        if columns == 0 || rows == 0 {
            return None;
        }

        // 型
        // 型なしはvec同様f32として扱う
        let spec_ty = chars.as_str();
        if spec_ty.is_empty() {
            return Some(Self::Matrix {
                columns,
                rows,
                type_kind: Box::new(PrimitiveType::default_float()),
            });
        }
        let ty = Self::parse_scalar(spec_ty)?;
        if !matches!(
            ty,
            Self::Integer {
                byte: 1 | 2 | 4 | 8,
                ..
            } | Self::Float { byte: 4 | 8 }
        ) {
            return None;
        }

        Some(Self::Matrix {
            columns,
            rows,
            type_kind: Box::new(ty),
        })
    }

    fn parse_number(iter: &mut Chars) -> Option<u32> {
        let s = iter.as_str();
        let end_index = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());

        if end_index == 0 {
            return None;
        }

        let num_str = &s[..end_index];
        let number = num_str.parse::<SizeCount>().ok()?;

        for _ in 0..num_str.chars().count() {
            iter.next();
        }

        Some(number)
    }

    fn get_byte(bit_width: SizeCount) -> Option<ByteCount> {
        if bit_width % BYTE_BIT_WIDTH != 0 {
            return None;
        }
        let byte = bit_width / BYTE_BIT_WIDTH;
        if (ByteCount::MAX as SizeCount) < byte {
            return None;
        }
        Some(byte as ByteCount)
    }
}

impl core::fmt::Display for PrimitiveType {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let rendered: String = {
            match self {
                Self::NamedStruct { name, .. } => name.clone(),
                Self::NamedEnum { name, .. } => name.clone(),
                Self::Unit => "void".to_string(),
                Self::Boolean => "bool".to_string(),
                Self::Integer { signed, byte } => {
                    let bit = (*byte as SizeCount) * BYTE_BIT_WIDTH;
                    if *signed {
                        format!("int_{bit}")
                    } else {
                        format!("uint_{bit}")
                    }
                }
                Self::Float { byte } => format!("float_{}", (*byte as SizeCount) * BYTE_BIT_WIDTH),
                Self::Tuple { elements } => format!(
                    "({}{})",
                    elements
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", "),
                    if elements.len() == 1 { "," } else { "" }
                ),
                Self::Struct { elements } => elements.iter().map(|elem| elem.to_string()).collect(),
                Self::Enumeration { variants } => {
                    variants.iter().map(|variant| variant.to_string()).collect()
                }
                Self::Range { type_kind } => format!("Range<{type_kind}>"),
                Self::Array { type_kind, size } => format!("{type_kind}[{size}]"),
                Self::Pointer { point } => format!("{point}_ptr"),
                Self::Function {
                    return_type,
                    arguments,
                } => format!(
                    "fn({})->{}",
                    arguments
                        .iter()
                        .map(|arg| arg.to_string())
                        .collect::<Vec<String>>()
                        .join("_"),
                    return_type
                ),
                Self::Vector {
                    type_kind,
                    dimension,
                } => format!("vec<{type_kind}>{dimension}"),
                Self::Matrix {
                    type_kind,
                    rows,
                    columns,
                } => format!("matrix<{type_kind}>{rows}x{columns}"),
            }
        };
        f.write_str(&rendered)
    }
}

#[derive(Debug, Clone)]
pub enum Value {
    Unit,
    Tuple {
        fields: Vec<Value>,
        tuple_type: PrimitiveType,
    },
    Enum {
        variant: usize,
        fields: Vec<Value>,
        enum_type: PrimitiveType,
    },
    Struct {
        fields: Vec<Value>,
        struct_type: PrimitiveType,
    },
    Array {
        elements: Vec<Value>,
        element_type: PrimitiveType,
    },
    Range {
        start: Integer,
        end: Integer,
        inclusive: bool,
    },
    Integer(Integer),
    Float(Float),
    Bool(bool),
    Pointer,
    String(String),
    Vector(Vector),
    Matrix(Matrix),
}

impl ToPrimitiveType for Value {
    fn to_type(&self) -> PrimitiveType {
        match self {
            Self::Unit => PrimitiveType::Unit,
            Self::Vector(vector) => vector.to_type(),
            Self::Matrix(matrix) => matrix.to_type(),
            Self::Tuple { tuple_type, .. } => tuple_type.clone(),
            Self::Struct { struct_type, .. } => struct_type.clone(),
            Self::Enum { enum_type, .. } => enum_type.clone(),
            Self::Array {
                elements,
                element_type,
            } => PrimitiveType::Array {
                type_kind: Box::new(element_type.clone()),
                size: elements.len() as u32,
            },
            Self::Range { start, .. } => PrimitiveType::Range {
                type_kind: Box::new(start.to_type()),
            },
            Self::Integer(integer) => integer.to_type(),
            Self::Float(float) => float.to_type(),
            Self::Bool(_) => PrimitiveType::Boolean,
            _ => unimplemented!(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Vector {
    Components {
        elements: Vec<Value>,
        element_type: PrimitiveType,
    },
    Vector3(Vector3<f32>),
    Vector4(Vector4<f32>),
}

#[derive(Debug, Clone)]
pub enum Matrix {
    Columns {
        columns: Vec<Value>,
        matrix_type: PrimitiveType,
    },
    Matrix3(Matrix3<f32>),
    Matrix4(Matrix4<f32>),
}

impl Mul for Matrix {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self::Output {
        match (self, rhs) {
            (Self::Matrix3(a), Self::Matrix3(b)) => Self::Matrix3(a * b),
            (Self::Matrix4(a), Self::Matrix4(b)) => Self::Matrix4(a * b),
            _ => panic!(),
        }
    }
}

impl<'b> Mul<&'b Matrix> for &Matrix {
    type Output = Matrix;

    fn mul(self, rhs: &'b Matrix) -> Self::Output {
        match (self, rhs) {
            (Matrix::Matrix3(a), Matrix::Matrix3(b)) => Matrix::Matrix3(*a * *b),
            (Matrix::Matrix4(a), Matrix::Matrix4(b)) => Matrix::Matrix4(*a * *b),
            _ => panic!(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum UnaryOperator {
    Negate,
    Not,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BinaryOperator {
    Addition,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    And,
    Or,
    Xor,
    LeftShift,
    RightShift,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ComparisonOperator {
    Equal,            // ==
    NotEqual,         // !=
    LessThan,         // <
    LessThanEqual,    // <=
    GreaterThan,      // >
    GreaterThanEqual, // >=
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LogicalOperator {
    Not, // !
    And, // &&
    Or,  // ||
}
