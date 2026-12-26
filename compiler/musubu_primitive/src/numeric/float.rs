use crate::{PrimitiveType, ToPrimitiveType};
use core::ops::{Add, Div, Mul, Sub};

#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub enum Float {
    Float32(f32),
    Float64(f64),
}

impl Float {
    pub fn new(value: &str, type_kind: &PrimitiveType) -> Option<Self> {
        let PrimitiveType::Float { byte } = type_kind else {
            return None;
        };
        let value = match *byte {
            4 => Self::Float32(value.parse().ok()?),
            8 => Self::Float64(value.parse().ok()?),
            _ => return None,
        };
        Some(value)
    }
}

impl ToPrimitiveType for Float {
    fn to_type(&self) -> PrimitiveType {
        match self {
            Self::Float32(_) => PrimitiveType::Float { byte: 4 },
            Self::Float64(_) => PrimitiveType::Float { byte: 8 },
        }
    }
}

const TYPE_MISMATCH_FLOAT: &str = "Type mismatch in Float operation";

impl Add for Float {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        match (self, rhs) {
            (Self::Float32(a), Self::Float32(b)) => Self::Float32(a + b),
            (Self::Float64(a), Self::Float64(b)) => Self::Float64(a + b),
            _ => panic!("{}", TYPE_MISMATCH_FLOAT),
        }
    }
}

impl Sub for Float {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        match (self, rhs) {
            (Self::Float32(a), Self::Float32(b)) => Self::Float32(a - b),
            (Self::Float64(a), Self::Float64(b)) => Self::Float64(a - b),
            _ => panic!("{}", TYPE_MISMATCH_FLOAT),
        }
    }
}

impl Mul for Float {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self {
        match (self, rhs) {
            (Self::Float32(a), Self::Float32(b)) => Self::Float32(a * b),
            (Self::Float64(a), Self::Float64(b)) => Self::Float64(a * b),
            _ => panic!("{}", TYPE_MISMATCH_FLOAT),
        }
    }
}

impl Div for Float {
    type Output = Self;

    fn div(self, rhs: Self) -> Self {
        match (self, rhs) {
            (Self::Float32(a), Self::Float32(b)) => Self::Float32(a / b),
            (Self::Float64(a), Self::Float64(b)) => Self::Float64(a / b),
            _ => panic!("{}", TYPE_MISMATCH_FLOAT),
        }
    }
}

impl<'b> Add<&'b Float> for &Float {
    type Output = Float;

    fn add(self, rhs: &'b Float) -> Self::Output {
        match (self, rhs) {
            (Float::Float32(a), Float::Float32(b)) => Float::Float32(*a + *b),
            (Float::Float64(a), Float::Float64(b)) => Float::Float64(*a + *b),
            _ => panic!("{}", TYPE_MISMATCH_FLOAT),
        }
    }
}

impl<'b> Sub<&'b Float> for &Float {
    type Output = Float;

    fn sub(self, rhs: &'b Float) -> Self::Output {
        match (self, rhs) {
            (Float::Float32(a), Float::Float32(b)) => Float::Float32(*a - *b),
            (Float::Float64(a), Float::Float64(b)) => Float::Float64(*a - *b),
            _ => panic!("{}", TYPE_MISMATCH_FLOAT),
        }
    }
}

impl<'b> Mul<&'b Float> for &Float {
    type Output = Float;

    fn mul(self, rhs: &'b Float) -> Self::Output {
        match (self, rhs) {
            (Float::Float32(a), Float::Float32(b)) => Float::Float32(*a * *b),
            (Float::Float64(a), Float::Float64(b)) => Float::Float64(*a * *b),
            _ => panic!("{}", TYPE_MISMATCH_FLOAT),
        }
    }
}

impl<'b> Div<&'b Float> for &Float {
    type Output = Float;

    fn div(self, rhs: &'b Float) -> Self::Output {
        match (self, rhs) {
            (Float::Float32(a), Float::Float32(b)) => Float::Float32(*a / *b),
            (Float::Float64(a), Float::Float64(b)) => Float::Float64(*a / *b),
            _ => panic!("{}", TYPE_MISMATCH_FLOAT),
        }
    }
}
