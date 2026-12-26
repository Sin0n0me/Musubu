use super::*;

mod matrices;
mod vectors;

impl VM<'_> {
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
