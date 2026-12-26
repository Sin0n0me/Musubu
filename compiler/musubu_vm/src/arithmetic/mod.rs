use super::*;

mod matrices;
mod vectors;

impl VM<'_> {
    pub(super) fn eval_unary(op: &UnaryOperator, operand: &Value) -> VMResult<Value> {
        use Integer::*;
        use UnaryOperator::*;
        // Negation is -x (preserving floating signed zero). Integer !x flips all bits at the original width.
        let negate =
            |value: Option<Integer>| value.map(Value::Integer).ok_or(VMError::ArithmeticOverflow);
        match (op, operand) {
            (Negate, Value::Float(Float::Float32(x))) => Ok(Value::Float(Float::Float32(-x))),
            (Negate, Value::Float(Float::Float64(x))) => Ok(Value::Float(Float::Float64(-x))),
            (Negate, Value::Integer(Int8(x))) => negate(x.checked_neg().map(Int8)),
            (Negate, Value::Integer(Int16(x))) => negate(x.checked_neg().map(Int16)),
            (Negate, Value::Integer(Int32(x))) => negate(x.checked_neg().map(Int32)),
            (Negate, Value::Integer(Int64(x))) => negate(x.checked_neg().map(Int64)),
            (Not, Value::Bool(x)) => Ok(Value::Bool(!x)),
            (Not, Value::Integer(x)) => Ok(Value::Integer(match x {
                Int8(x) => Int8(!x),
                Int16(x) => Int16(!x),
                Int32(x) => Int32(!x),
                Int64(x) => Int64(!x),
                Uint8(x) => Uint8(!x),
                Uint16(x) => Uint16(!x),
                Uint32(x) => Uint32(!x),
                Uint64(x) => Uint64(!x),
            })),
            _ => Err(VMError::InvalidOperand),
        }
    }

    pub(super) fn eval_binop(op: &BinaryOperator, l: &Value, r: &Value) -> VMResult<Value> {
        if let (Value::Integer(a), Value::Integer(b)) = (l, r) {
            return checked_integer(op, a, b).map(Value::Integer);
        }
        if matches!(l, Value::Matrix(_)) || matches!(r, Value::Matrix(_)) {
            return Self::eval_matrix_operator(op, l, r);
        }
        if matches!(l, Value::Vector(_)) || matches!(r, Value::Vector(_)) {
            return Self::eval_vector_operator(op, l, r);
        }
        if let (Value::Float(a), Value::Float(b)) = (l, r) {
            if a.to_type() != b.to_type() {
                return Err(VMError::InvalidOperand);
            }
            return Ok(Value::Float(match op {
                BinaryOperator::Addition => a + b,
                BinaryOperator::Subtract => a - b,
                BinaryOperator::Multiply => a * b,
                BinaryOperator::Divide => a / b,
                _ => return Err(VMError::InvalidOperand),
            }));
        }
        Err(VMError::InvalidOperand)
    }

    pub(super) fn eval_cmp(op: &ComparisonOperator, l: &Value, r: &Value) -> VMResult<Value> {
        use core::cmp::Ordering;
        let ordering = match (l, r) {
            (Value::Integer(a), Value::Integer(b)) if a.to_type() == b.to_type() => {
                a.partial_cmp(b)
            }
            (Value::Float(a), Value::Float(b)) if a.to_type() == b.to_type() => a.partial_cmp(b),
            (Value::Bool(a), Value::Bool(b)) => a.partial_cmp(b),
            _ => return Err(VMError::InvalidOperand),
        };
        let result = match op {
            ComparisonOperator::Equal => ordering == Some(Ordering::Equal),
            ComparisonOperator::NotEqual => ordering != Some(Ordering::Equal),
            ComparisonOperator::LessThan => ordering == Some(Ordering::Less),
            ComparisonOperator::LessThanEqual => {
                matches!(ordering, Some(Ordering::Less | Ordering::Equal))
            }
            ComparisonOperator::GreaterThan => ordering == Some(Ordering::Greater),
            ComparisonOperator::GreaterThanEqual => {
                matches!(ordering, Some(Ordering::Greater | Ordering::Equal))
            }
        };
        Ok(Value::Bool(result))
    }
}

pub(super) fn checked_integer(
    op: &BinaryOperator,
    lhs: &Integer,
    rhs: &Integer,
) -> VMResult<Integer> {
    macro_rules! calculate {
        ($($kind:ident),*) => {
            match (lhs, rhs) {
                $((Integer::$kind(a), Integer::$kind(b)) => {
                    if matches!(op, BinaryOperator::Divide) && *b == 0 {
                        return Err(VMError::DivisionByZero);
                    }
                    let value = match op {
                        BinaryOperator::Addition => a.checked_add(*b),
                        BinaryOperator::Subtract => a.checked_sub(*b),
                        BinaryOperator::Multiply => a.checked_mul(*b),
                        BinaryOperator::Divide => a.checked_div(*b),
                        _ => return Err(VMError::InvalidOperand),
                    };
                    value.map(Integer::$kind).ok_or(VMError::ArithmeticOverflow)
                }),*
                _ => Err(VMError::InvalidOperand),
            }
        };
    }
    calculate!(Int8, Int16, Int32, Int64, Uint8, Uint16, Uint32, Uint64)
}
