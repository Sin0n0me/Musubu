use super::*;

impl VM<'_> {
    pub(super) fn eval_vector_operator(
        op: &BinaryOperator,
        lhs: &Value,
        rhs: &Value,
    ) -> VMResult<Value> {
        let (vector, left, right) = match (op, lhs, rhs) {
            (
                BinaryOperator::Addition | BinaryOperator::Subtract,
                Value::Vector(a),
                Value::Vector(b),
            ) if a.to_type() == b.to_type() => (a, a.components(), b.components()),
            (BinaryOperator::Multiply | BinaryOperator::Divide, Value::Vector(a), scalar)
                if scalar_matches(a, scalar) =>
            {
                let elements = a.components();
                let count = elements.len();
                (a, elements, vec![scalar.clone(); count])
            }
            (BinaryOperator::Multiply, scalar, Value::Vector(b)) if scalar_matches(b, scalar) => {
                let elements = b.components();
                (b, vec![scalar.clone(); elements.len()], elements)
            }
            _ => return Err(VMError::InvalidOperand),
        };
        // Component-wise: (a +/- b)[i] = a[i] +/- b[i]; (a * s)[i] = a[i] * s;
        // (s * a)[i] = s * a[i]; (a / s)[i] = a[i] / s (integers truncate toward zero).
        let elements = left
            .iter()
            .zip(&right)
            .map(|(l, r)| {
                if let (Value::Integer(a), Value::Integer(b)) = (l, r) {
                    checked_integer(op, a, b).map(Value::Integer)
                } else {
                    Self::eval_binop(op, l, r)
                }
            })
            .collect::<VMResult<Vec<_>>>()?;
        let PrimitiveType::Vector { type_kind, .. } = vector.to_type() else {
            unreachable!();
        };
        Ok(Value::Vector(Vector::Components {
            elements,
            element_type: *type_kind,
        }))
    }
}

fn scalar_matches(vector: &Vector, scalar: &Value) -> bool {
    let PrimitiveType::Vector { type_kind, .. } = vector.to_type() else {
        return false;
    };
    matches!(scalar, Value::Integer(_) | Value::Float(_)) && scalar.to_type() == *type_kind
}
