use crate::{PrimitiveType, ToPrimitiveType};
use core::ops::{Add, Div, Mul, Sub};

const TYPE_MISMATCH: &str = "Type mismatch in Integer operation";
const DIV_BY_ZERO: &str = "Division by zero";

#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub enum Integer {
    Int8(i8),
    Int16(i16),
    Int32(i32),
    Int64(i64),
    Uint8(u8),
    Uint16(u16),
    Uint32(u32),
    Uint64(u64),
}

impl Integer {
    pub fn checked_successor(&self) -> Option<Self> {
        // Successor = current + 1; checked addition prevents wraparound at the type maximum.
        match self {
            Self::Int8(value) => value.checked_add(1).map(Self::Int8),
            Self::Int16(value) => value.checked_add(1).map(Self::Int16),
            Self::Int32(value) => value.checked_add(1).map(Self::Int32),
            Self::Int64(value) => value.checked_add(1).map(Self::Int64),
            Self::Uint8(value) => value.checked_add(1).map(Self::Uint8),
            Self::Uint16(value) => value.checked_add(1).map(Self::Uint16),
            Self::Uint32(value) => value.checked_add(1).map(Self::Uint32),
            Self::Uint64(value) => value.checked_add(1).map(Self::Uint64),
        }
    }

    pub fn new(value: &str, type_kind: &PrimitiveType) -> Option<Self> {
        let PrimitiveType::Integer { signed, byte } = type_kind else {
            return None;
        };
        let value = match (*signed, *byte) {
            (true, 1) => Self::Int8(value.parse().ok()?),
            (true, 2) => Self::Int16(value.parse().ok()?),
            (true, 4) => Self::Int32(value.parse().ok()?),
            (true, 8) => Self::Int64(value.parse().ok()?),
            (false, 1) => Self::Uint8(value.parse().ok()?),
            (false, 2) => Self::Uint16(value.parse().ok()?),
            (false, 4) => Self::Uint32(value.parse().ok()?),
            (false, 8) => Self::Uint64(value.parse().ok()?),
            _ => return None,
        };
        Some(value)
    }

    pub fn is_zero(&self) -> bool {
        match self {
            Self::Int8(v) => *v == 0,
            Self::Int16(v) => *v == 0,
            Self::Int32(v) => *v == 0,
            Self::Int64(v) => *v == 0,
            Self::Uint8(v) => *v == 0,
            Self::Uint16(v) => *v == 0,
            Self::Uint32(v) => *v == 0,
            Self::Uint64(v) => *v == 0,
        }
    }
}

impl ToPrimitiveType for Integer {
    fn to_type(&self) -> PrimitiveType {
        match self {
            Self::Int8(_) => PrimitiveType::Integer {
                signed: true,
                byte: 1,
            },
            Self::Int16(_) => PrimitiveType::Integer {
                signed: true,
                byte: 2,
            },
            Self::Int32(_) => PrimitiveType::Integer {
                signed: true,
                byte: 4,
            },
            Self::Int64(_) => PrimitiveType::Integer {
                signed: true,
                byte: 8,
            },
            Self::Uint8(_) => PrimitiveType::Integer {
                signed: false,
                byte: 1,
            },
            Self::Uint16(_) => PrimitiveType::Integer {
                signed: false,
                byte: 2,
            },
            Self::Uint32(_) => PrimitiveType::Integer {
                signed: false,
                byte: 4,
            },
            Self::Uint64(_) => PrimitiveType::Integer {
                signed: false,
                byte: 8,
            },
        }
    }
}

impl Add for Integer {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        match (self, rhs) {
            (Self::Int8(a), Self::Int8(b)) => Self::Int8(a + b),
            (Self::Int16(a), Self::Int16(b)) => Self::Int16(a + b),
            (Self::Int32(a), Self::Int32(b)) => Self::Int32(a + b),
            (Self::Int64(a), Self::Int64(b)) => Self::Int64(a + b),
            (Self::Uint8(a), Self::Uint8(b)) => Self::Uint8(a + b),
            (Self::Uint16(a), Self::Uint16(b)) => Self::Uint16(a + b),
            (Self::Uint32(a), Self::Uint32(b)) => Self::Uint32(a + b),
            (Self::Uint64(a), Self::Uint64(b)) => Self::Uint64(a + b),
            _ => panic!("{}", TYPE_MISMATCH),
        }
    }
}
impl Sub for Integer {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        match (self, rhs) {
            (Self::Int8(a), Self::Int8(b)) => Self::Int8(a - b),
            (Self::Int16(a), Self::Int16(b)) => Self::Int16(a - b),
            (Self::Int32(a), Self::Int32(b)) => Self::Int32(a - b),
            (Self::Int64(a), Self::Int64(b)) => Self::Int64(a - b),
            (Self::Uint8(a), Self::Uint8(b)) => Self::Uint8(a - b),
            (Self::Uint16(a), Self::Uint16(b)) => Self::Uint16(a - b),
            (Self::Uint32(a), Self::Uint32(b)) => Self::Uint32(a - b),
            (Self::Uint64(a), Self::Uint64(b)) => Self::Uint64(a - b),
            _ => panic!("{}", TYPE_MISMATCH),
        }
    }
}

impl Mul for Integer {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self::Output {
        match (self, rhs) {
            (Self::Int8(a), Self::Int8(b)) => Self::Int8(a * b),
            (Self::Int16(a), Self::Int16(b)) => Self::Int16(a * b),
            (Self::Int32(a), Self::Int32(b)) => Self::Int32(a * b),
            (Self::Int64(a), Self::Int64(b)) => Self::Int64(a * b),
            (Self::Uint8(a), Self::Uint8(b)) => Self::Uint8(a * b),
            (Self::Uint16(a), Self::Uint16(b)) => Self::Uint16(a * b),
            (Self::Uint32(a), Self::Uint32(b)) => Self::Uint32(a * b),
            (Self::Uint64(a), Self::Uint64(b)) => Self::Uint64(a * b),
            _ => panic!("{}", TYPE_MISMATCH),
        }
    }
}

impl Div for Integer {
    type Output = Self;

    fn div(self, rhs: Self) -> Self::Output {
        if rhs.clone().is_zero() {
            panic!("{}", DIV_BY_ZERO);
        }

        match (self, rhs) {
            (Self::Int8(a), Self::Int8(b)) => Self::Int8(a / b),
            (Self::Int16(a), Self::Int16(b)) => Self::Int16(a / b),
            (Self::Int32(a), Self::Int32(b)) => Self::Int32(a / b),
            (Self::Int64(a), Self::Int64(b)) => Self::Int64(a / b),
            (Self::Uint8(a), Self::Uint8(b)) => Self::Uint8(a / b),
            (Self::Uint16(a), Self::Uint16(b)) => Self::Uint16(a / b),
            (Self::Uint32(a), Self::Uint32(b)) => Self::Uint32(a / b),
            (Self::Uint64(a), Self::Uint64(b)) => Self::Uint64(a / b),
            _ => panic!("{}", TYPE_MISMATCH),
        }
    }
}

impl<'b> Add<&'b Integer> for &Integer {
    type Output = Integer;

    fn add(self, rhs: &'b Integer) -> Self::Output {
        match (self, rhs) {
            (Integer::Int8(a), Integer::Int8(b)) => Integer::Int8(*a + *b),
            (Integer::Int16(a), Integer::Int16(b)) => Integer::Int16(*a + *b),
            (Integer::Int32(a), Integer::Int32(b)) => Integer::Int32(*a + *b),
            (Integer::Int64(a), Integer::Int64(b)) => Integer::Int64(*a + *b),
            (Integer::Uint8(a), Integer::Uint8(b)) => Integer::Uint8(*a + *b),
            (Integer::Uint16(a), Integer::Uint16(b)) => Integer::Uint16(*a + *b),
            (Integer::Uint32(a), Integer::Uint32(b)) => Integer::Uint32(*a + *b),
            (Integer::Uint64(a), Integer::Uint64(b)) => Integer::Uint64(*a + *b),
            _ => panic!("{}", TYPE_MISMATCH),
        }
    }
}

impl<'b> Sub<&'b Integer> for &Integer {
    type Output = Integer;

    fn sub(self, rhs: &'b Integer) -> Self::Output {
        match (self, rhs) {
            (Integer::Int8(a), Integer::Int8(b)) => Integer::Int8(*a - *b),
            (Integer::Int16(a), Integer::Int16(b)) => Integer::Int16(*a - *b),
            (Integer::Int32(a), Integer::Int32(b)) => Integer::Int32(*a - *b),
            (Integer::Int64(a), Integer::Int64(b)) => Integer::Int64(*a - *b),
            (Integer::Uint8(a), Integer::Uint8(b)) => Integer::Uint8(*a - *b),
            (Integer::Uint16(a), Integer::Uint16(b)) => Integer::Uint16(*a - *b),
            (Integer::Uint32(a), Integer::Uint32(b)) => Integer::Uint32(*a - *b),
            (Integer::Uint64(a), Integer::Uint64(b)) => Integer::Uint64(*a - *b),
            _ => panic!("{}", TYPE_MISMATCH),
        }
    }
}

impl<'b> Mul<&'b Integer> for &Integer {
    type Output = Integer;

    fn mul(self, rhs: &'b Integer) -> Self::Output {
        match (self, rhs) {
            (Integer::Int8(a), Integer::Int8(b)) => Integer::Int8(*a * *b),
            (Integer::Int16(a), Integer::Int16(b)) => Integer::Int16(*a * *b),
            (Integer::Int32(a), Integer::Int32(b)) => Integer::Int32(*a * *b),
            (Integer::Int64(a), Integer::Int64(b)) => Integer::Int64(*a * *b),
            (Integer::Uint8(a), Integer::Uint8(b)) => Integer::Uint8(*a * *b),
            (Integer::Uint16(a), Integer::Uint16(b)) => Integer::Uint16(*a * *b),
            (Integer::Uint32(a), Integer::Uint32(b)) => Integer::Uint32(*a * *b),
            (Integer::Uint64(a), Integer::Uint64(b)) => Integer::Uint64(*a * *b),
            _ => panic!("{}", TYPE_MISMATCH),
        }
    }
}

impl<'b> Div<&'b Integer> for &Integer {
    type Output = Integer;

    fn div(self, rhs: &'b Integer) -> Self::Output {
        if rhs.is_zero() {
            panic!("{}", DIV_BY_ZERO);
        }

        match (self, rhs) {
            (Integer::Int8(a), Integer::Int8(b)) => Integer::Int8(*a / *b),
            (Integer::Int16(a), Integer::Int16(b)) => Integer::Int16(*a / *b),
            (Integer::Int32(a), Integer::Int32(b)) => Integer::Int32(*a / *b),
            (Integer::Int64(a), Integer::Int64(b)) => Integer::Int64(*a / *b),
            (Integer::Uint8(a), Integer::Uint8(b)) => Integer::Uint8(*a / *b),
            (Integer::Uint16(a), Integer::Uint16(b)) => Integer::Uint16(*a / *b),
            (Integer::Uint32(a), Integer::Uint32(b)) => Integer::Uint32(*a / *b),
            (Integer::Uint64(a), Integer::Uint64(b)) => Integer::Uint64(*a / *b),
            _ => panic!("{}", TYPE_MISMATCH),
        }
    }
}
