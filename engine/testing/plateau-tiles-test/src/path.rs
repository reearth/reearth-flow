use serde_json::Value;

/// Looks up `path` in `value`: `.` separates object keys and `[i]` indexes an array, as in
/// `a.b[0].c`. Returns None when a step is missing or the path is malformed.
pub fn get<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = value;
    for step in path.split('.') {
        let (key, indices) = step.split_at(step.find('[').unwrap_or(step.len()));
        if !key.is_empty() {
            current = current.as_object()?.get(key)?;
        }
        for index in indices.split('[').skip(1) {
            let i: usize = index.strip_suffix(']')?.parse().ok()?;
            current = current.as_array()?.get(i)?;
        }
    }
    Some(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn walks_keys_and_indices() {
        let v = json!({"a": {"b": [{"c": 1}, [2, 3]]}, "gml:id": "x"});
        assert_eq!(get(&v, "a.b[0].c"), Some(&json!(1)));
        assert_eq!(get(&v, "a.b[1][1]"), Some(&json!(3)));
        assert_eq!(get(&v, "gml:id"), Some(&json!("x")));
        assert_eq!(get(&v, "a.b[2]"), None);
        assert_eq!(get(&v, "a.x"), None);
        assert_eq!(get(&v, "a.b[x]"), None);
        assert_eq!(get(&v, "a[0]"), None);
    }
}
