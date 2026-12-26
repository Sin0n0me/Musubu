mod matrices;
mod vectors;

use crate::{TypeCheckError, TypeCheckResult, TypeChecker};
use alloc::format;
use alloc::string::ToString;
use musubu_ast::AssignOperator;
use musubu_primitive::*;
use musubu_scope::TypeSymbol;

impl TypeChecker {
    pub fn check_unary_operator(
        &self,
        operator: &UnaryOperator,
        operand: TypeSymbol,
    ) -> TypeCheckResult<TypeSymbol> {
        let (op, reason) = match (operator, &operand.type_kind) {
            (
                UnaryOperator::Negate,
                PrimitiveType::Integer { signed: true, .. } | PrimitiveType::Float { .. },
            )
            | (UnaryOperator::Not, PrimitiveType::Boolean | PrimitiveType::Integer { .. }) => {
                return Ok(TypeSymbol::new(operand.type_kind));
            }
            (UnaryOperator::Negate, _) => ("-", "expected a signed integer or float"),
            (UnaryOperator::Not, _) => ("!", "expected a boolean or integer"),
        };
        Err(TypeCheckError::InvalidOperation {
            op: op.into(),
            reason: format!("{reason}, found {}", operand.type_kind),
        })
    }

    pub fn check_binary_operator(
        &self,
        operator: &BinaryOperator,
        lhs: TypeSymbol,
        rhs: TypeSymbol,
    ) -> TypeCheckResult<TypeSymbol> {
        if matches!(lhs.type_kind, PrimitiveType::Matrix { .. })
            || matches!(rhs.type_kind, PrimitiveType::Matrix { .. })
        {
            return self
                .check_matrix_operator(operator, &lhs.type_kind, &rhs.type_kind)
                .map(TypeSymbol::new);
        }
        if matches!(lhs.type_kind, PrimitiveType::Vector { .. })
            || matches!(rhs.type_kind, PrimitiveType::Vector { .. })
        {
            return self
                .check_vector_operator(operator, &lhs.type_kind, &rhs.type_kind)
                .map(TypeSymbol::new);
        }
        self.validate_binary_operand(&lhs, &rhs)?;

        match operator {
            BinaryOperator::Addition
            | BinaryOperator::Subtract
            | BinaryOperator::Multiply
            | BinaryOperator::Divide => {
                if !lhs.type_kind.is_scalar_type() {
                    return Err(TypeCheckError::InvalidOperation {
                        op: format!("{operator:?} lhs: {lhs:?} rhs: {rhs:?}"),
                        reason: "unsupported binary operator".into(),
                    });
                }
            }
            BinaryOperator::Modulo
            | BinaryOperator::And
            | BinaryOperator::Or
            | BinaryOperator::Xor
            | BinaryOperator::LeftShift
            | BinaryOperator::RightShift => {
                if !lhs.type_kind.is_integer() {
                    return Err(TypeCheckError::InvalidOperation {
                        op: format!("{operator:?}"),
                        reason: "unsupported binary operator".into(),
                    });
                }
            }
        }

        Ok(lhs)
    }

    pub fn check_assign_operator(
        &self,
        operator: &AssignOperator,
        lhs: TypeSymbol,
        rhs: TypeSymbol,
    ) -> TypeCheckResult<TypeSymbol> {
        if (matches!(lhs.type_kind, PrimitiveType::Matrix { .. })
            || matches!(rhs.type_kind, PrimitiveType::Matrix { .. }))
            && !matches!(operator, AssignOperator::Assign)
        {
            return self.check_matrix_assignment(operator, lhs, rhs);
        }
        if matches!(lhs.type_kind, PrimitiveType::Vector { .. })
            && !matches!(operator, AssignOperator::Assign)
        {
            return self.check_vector_assignment(operator, lhs, rhs);
        }
        self.validate_binary_operand(&lhs, &rhs)?;

        if !lhs.is_mutable() {
            return Err(TypeCheckError::NotMutable {
                name: lhs.type_kind.to_string(), // TODO
            });
        }

        match operator {
            AssignOperator::Assign => {}
            AssignOperator::AddAssign
            | AssignOperator::SubAssign
            | AssignOperator::MulAssign
            | AssignOperator::DivAssign => {
                if !lhs.type_kind.is_scalar_type() {
                    return Err(TypeCheckError::InvalidOperation {
                        op: format!("{operator:?}"),
                        reason: "unsupported assign operator".into(),
                    });
                }
            }
            AssignOperator::ModAssign
            | AssignOperator::AndAssign
            | AssignOperator::OrAssign
            | AssignOperator::XorAssign
            | AssignOperator::LeftShiftAssign
            | AssignOperator::RightShiftAssign => {
                if !lhs.type_kind.is_integer() {
                    return Err(TypeCheckError::InvalidOperation {
                        op: format!("{operator:?}"),
                        reason: "unsupported assign operator".into(),
                    });
                }
            }
        }

        Ok(lhs)
    }

    pub fn check_comparison_operator(
        &self,
        operator: &ComparisonOperator,
        lhs: TypeSymbol,
        rhs: TypeSymbol,
    ) -> TypeCheckResult<TypeSymbol> {
        self.validate_binary_operand(&lhs, &rhs)?;

        match operator {
            ComparisonOperator::Equal | ComparisonOperator::NotEqual => {
                if !lhs.type_kind.is_scalar_type() && !lhs.type_kind.is_boolean() {
                    return Err(TypeCheckError::InvalidOperation {
                        op: format!("{operator:?}"),
                        reason: "unsupported comparison operator".into(),
                    });
                }
            }
            ComparisonOperator::LessThan
            | ComparisonOperator::LessThanEqual
            | ComparisonOperator::GreaterThan
            | ComparisonOperator::GreaterThanEqual => {
                if !lhs.type_kind.is_scalar_type() {
                    return Err(TypeCheckError::InvalidOperation {
                        op: format!("{operator:?}"),
                        reason: "unsupported comparison operator".into(),
                    });
                }
            }
        }

        Ok(TypeSymbol::new(PrimitiveType::Boolean))
    }

    pub fn check_logical_operator(
        &self,
        operator: &LogicalOperator,
        lhs: TypeSymbol,
        rhs: TypeSymbol,
    ) -> TypeCheckResult<TypeSymbol> {
        self.validate_binary_operand(&lhs, &rhs)?;

        if !lhs.type_kind.is_boolean() {
            return Err(TypeCheckError::InvalidOperation {
                op: format!("{operator:?}"),
                reason: "unsupported logical operator".into(),
            });
        }

        Ok(lhs)
    }

    fn validate_binary_operand(&self, lhs: &TypeSymbol, rhs: &TypeSymbol) -> TypeCheckResult<()> {
        if !lhs.is_same_type(rhs) {
            return Err(TypeCheckError::TypeMismatch {
                expected: lhs.type_kind.clone(),
                found: rhs.type_kind.clone(),
            });
        }

        if lhs.type_kind.is_pointer() {
            return Err(TypeCheckError::InvalidOperation {
                op: "binary operation".to_string(),
                reason: "pointer operations are not supported".to_string(),
            });
        }

        Ok(())
    }
}
