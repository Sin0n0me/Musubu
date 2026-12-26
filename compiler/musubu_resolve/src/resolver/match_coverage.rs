use crate::{ResolveResult, errors::ResolveError};
use alloc::{vec, vec::Vec};
use musubu_hir::HIRMatchPattern as Pattern;
use musubu_primitive::PrimitiveType;

pub(super) fn useful(
    previous: &[Pattern],
    candidate: &Pattern,
    ty: &PrimitiveType,
) -> ResolveResult<bool> {
    let rows = previous.iter().map(|p| vec![p.clone()]).collect::<Vec<_>>();
    useful_row(&rows, &[candidate.clone()], &[ty.clone()], 0)
}

// Specialize each enum constructor into its payload columns. A candidate is
// useful when at least one combination remains uncovered by earlier rows.
fn useful_row(
    matrix: &[Vec<Pattern>],
    row: &[Pattern],
    types: &[PrimitiveType],
    depth: usize,
) -> ResolveResult<bool> {
    // An earlier row of bindings/wildcards already covers every remaining value.
    if matrix.iter().any(|row| {
        row.iter()
            .all(|p| matches!(p, Pattern::Wildcard | Pattern::Binding(_)))
    }) {
        return Ok(false);
    }
    if row.is_empty() {
        return Ok(matrix.is_empty());
    }
    // Specialization may introduce more columns than the source pattern contains.
    if depth >= 128 {
        return Err(ResolveError::Unsupported {
            feature: "match coverage nesting limit exceeded",
        });
    }
    if let PrimitiveType::NamedEnum { variants, .. } = &types[0] {
        for (index, variant) in variants.iter().enumerate() {
            let Some(candidate) = specialize(row, index, variant.fields.len()) else {
                continue;
            };
            let specialized = matrix
                .iter()
                .filter_map(|row| specialize(row, index, variant.fields.len()))
                .collect::<Vec<_>>();
            let mut next_types = variant
                .fields
                .iter()
                .map(|(_, ty)| ty.clone())
                .collect::<Vec<_>>();
            next_types.extend_from_slice(&types[1..]);
            if useful_row(&specialized, &candidate, &next_types, depth + 1)? {
                return Ok(true);
            }
        }
        Ok(false)
    } else if matches!(&types[0], PrimitiveType::Tuple { .. } | PrimitiveType::Unit) {
        let elements = match &types[0] {
            PrimitiveType::Tuple { elements } => elements.as_slice(),
            _ => &[],
        };
        let Some(candidate) = specialize(row, 0, elements.len()) else {
            return Ok(false);
        };
        let specialized = matrix
            .iter()
            .filter_map(|row| specialize(row, 0, elements.len()))
            .collect::<Vec<_>>();
        let mut next_types = elements.to_vec();
        next_types.extend_from_slice(&types[1..]);
        useful_row(&specialized, &candidate, &next_types, depth + 1)
    } else {
        // Scalar columns cannot discriminate between arms. Skip the whole run at once.
        let count = types
            .iter()
            .take_while(|ty| {
                !matches!(
                    ty,
                    PrimitiveType::NamedEnum { .. }
                        | PrimitiveType::Tuple { .. }
                        | PrimitiveType::Unit
                )
            })
            .count();
        let next = matrix
            .iter()
            .map(|row| row[count..].to_vec())
            .collect::<Vec<_>>();
        useful_row(&next, &row[count..], &types[count..], depth + 1)
    }
}

fn specialize(row: &[Pattern], index: usize, count: usize) -> Option<Vec<Pattern>> {
    let mut payload = vec![Pattern::Wildcard; count];
    if let Pattern::Tuple(fields) = &row[0] {
        for (i, pattern) in fields {
            *payload.get_mut(*i)? = pattern.clone();
        }
    }
    if let Pattern::Variant {
        index: found,
        fields,
    } = &row[0]
    {
        if *found != index {
            return None;
        }
        for (i, pattern) in fields {
            *payload.get_mut(*i)? = pattern.clone();
        }
    }
    payload.extend_from_slice(&row[1..]);
    Some(payload)
}
