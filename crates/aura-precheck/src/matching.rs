//! Exhaustiveness of a match (E-207) and arms that nothing reaches (W-208), by the usefulness of a
//! pattern after others.

use crate::types::Type;

/// A pattern reduced to its constructors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A variable or `_`.
    Any,
    /// A constructor, a literal, a pair or the unit value, with its parts.
    Of(String, Vec<Shape>),
}

/// The constructors of a type, with the types of their parts. `None` for a type that has none, or more
/// than a match can list.
pub type Ctors<'a> = &'a dyn Fn(&Type) -> Option<Vec<(String, Vec<Type>)>>;

/// A value that `row` matches and none of `rows` does, as text, one entry for each column.
fn useful(
    rows: &[Vec<Shape>],
    row: &[Shape],
    types: &[Type],
    ctors: Ctors<'_>,
) -> Option<Vec<String>> {
    let Some((first, rest)) = row.split_first() else {
        return rows.is_empty().then(Vec::new);
    };
    let (ty, others) = types.split_first()?;
    let split = |name: &str, n: usize| -> Vec<Vec<Shape>> {
        rows.iter()
            .filter_map(|r| {
                let (head, tail) = r.split_first()?;
                let mut out = match head {
                    Shape::Any => vec![Shape::Any; n],
                    Shape::Of(m, parts) if m == name && parts.len() == n => parts.clone(),
                    Shape::Of(..) => return None,
                };
                out.extend_from_slice(tail);
                Some(out)
            })
            .collect()
    };
    let into = |name: &str, parts: &[Shape], part_types: &[Type]| {
        let row = [parts, rest].concat();
        let types = [part_types, others].concat();
        let mut found = useful(&split(name, parts.len()), &row, &types, ctors)?;
        let tail = found.split_off(parts.len());
        let head = match (name, found.len()) {
            (_, 0) => name.to_string(),
            (",", _) => format!("({})", found.join(", ")),
            _ => format!("{name}({})", found.join(", ")),
        };
        Some([vec![head], tail].concat())
    };
    match first {
        Shape::Of(name, parts) => {
            let part_types = ctors(ty)
                .into_iter()
                .flatten()
                .find(|(n, ts)| n == name && ts.len() == parts.len())
                .map_or_else(|| vec![Type::Unknown; parts.len()], |(_, ts)| ts);
            into(name, parts, &part_types)
        }
        Shape::Any => {
            let used = |name: &str| {
                rows.iter()
                    .any(|r| matches!(r.first(), Some(Shape::Of(n, _)) if n == name))
            };
            if let Some(all) = ctors(ty)
                && all.iter().any(|(n, _)| used(n))
            {
                return all
                    .iter()
                    .find_map(|(n, ts)| into(n, &vec![Shape::Any; ts.len()], ts));
            }
            // No row tells the constructors apart, or a match cannot list them.
            let rest_rows: Vec<Vec<Shape>> = rows
                .iter()
                .filter(|r| r.first() == Some(&Shape::Any))
                .map(|r| r[1..].to_vec())
                .collect();
            let found = useful(&rest_rows, rest, others, ctors)?;
            Some([vec!["_".to_string()], found].concat())
        }
    }
}

/// A value of type `ty` that no pattern matches, as text.
pub fn missing(pats: &[Shape], ty: &Type, ctors: Ctors<'_>) -> Option<String> {
    let rows: Vec<Vec<Shape>> = pats.iter().map(|p| vec![p.clone()]).collect();
    useful(&rows, &[Shape::Any], std::slice::from_ref(ty), ctors)?
        .into_iter()
        .next()
}

/// The places of the patterns that match nothing the ones before them leave.
pub fn unreachable(pats: &[Shape], ty: &Type, ctors: Ctors<'_>) -> Vec<usize> {
    let rows: Vec<Vec<Shape>> = pats.iter().map(|p| vec![p.clone()]).collect();
    (0..pats.len())
        .filter(|&i| useful(&rows[..i], &rows[i], std::slice::from_ref(ty), ctors).is_none())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctors(t: &Type) -> Option<Vec<(String, Vec<Type>)>> {
        match t {
            Type::Bool => Some(vec![("true".into(), vec![]), ("false".into(), vec![])]),
            Type::Data(_, args) => Some(vec![
                ("Nil".into(), vec![]),
                ("Cons".into(), vec![args[0].clone(), t.clone()]),
            ]),
            Type::Pair(a, b) => Some(vec![(",".into(), vec![(**a).clone(), (**b).clone()])]),
            _ => None,
        }
    }

    fn of(name: &str, parts: Vec<Shape>) -> Shape {
        Shape::Of(name.into(), parts)
    }

    #[test]
    fn a_missing_case_is_named() {
        let list = Type::Data("List".into(), vec![Type::Bool]);
        let nil = of("Nil", vec![]);
        let one = of("Cons", vec![of("true", vec![]), Shape::Any]);
        assert_eq!(
            missing(&[nil.clone(), one.clone()], &list, &ctors).as_deref(),
            Some("Cons(false, _)")
        );
        assert_eq!(missing(&[nil, one, Shape::Any], &list, &ctors), None);
        let pair = Type::Pair(Type::Bool.into(), Type::Bool.into());
        let p = of(",", vec![of("true", vec![]), Shape::Any]);
        assert_eq!(missing(&[p], &pair, &ctors).as_deref(), Some("(false, _)"));
        assert_eq!(
            missing(&[of("1", vec![])], &Type::Int, &ctors).as_deref(),
            Some("_")
        );
    }

    #[test]
    fn an_arm_after_a_wildcard_is_unreachable() {
        let pats = [Shape::Any, of("true", vec![])];
        assert_eq!(unreachable(&pats, &Type::Bool, &ctors), [1]);
    }
}
