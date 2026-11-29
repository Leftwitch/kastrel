//! Minimal YAML emitter producing js-yaml-like block output (indent 2, sequences indented
//! inside mappings, single-quoted strings when needed). Used for `mods.yml`, `export.r2x`
//! and `_state` files so r2modman (and humans) can read them.
//!
//! Parsing is done with `serde_yaml_ng` into `serde_json::Value`.

use serde_json::Value;

pub fn to_string(v: &Value) -> String {
    let mut out = String::new();
    emit_block(v, 0, &mut out);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub fn parse(text: &str) -> crate::Result<Value> {
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    let v: Value = serde_yaml_ng::from_str(text)?;
    Ok(v)
}

fn indent(n: usize, out: &mut String) {
    for _ in 0..n {
        out.push(' ');
    }
}

fn is_inline(v: &Value) -> bool {
    match v {
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => true,
    }
}

fn emit_block(v: &Value, level: usize, out: &mut String) {
    match v {
        Value::Array(items) if !items.is_empty() => {
            for item in items {
                indent(level, out);
                out.push_str("- ");
                emit_seq_item(item, level + 2, out);
            }
        }
        Value::Object(map) if !map.is_empty() => {
            for (k, val) in map {
                indent(level, out);
                emit_key_value(k, val, level, out);
            }
        }
        other => {
            out.push_str(&scalar(other, level));
            out.push('\n');
        }
    }
}

fn emit_key_value(k: &str, val: &Value, level: usize, out: &mut String) {
    out.push_str(&scalar_str(k, level));
    out.push(':');
    if is_inline(val) {
        out.push(' ');
        out.push_str(&scalar(val, level + 2));
        out.push('\n');
    } else {
        out.push('\n');
        // js-yaml default: sequences inside mappings are indented
        emit_block(val, level + 2, out);
    }
}

/// Item after "- " at column `level` (the content column).
fn emit_seq_item(item: &Value, level: usize, out: &mut String) {
    match item {
        Value::Object(map) if !map.is_empty() => {
            let mut first = true;
            for (k, val) in map {
                if !first {
                    indent(level, out);
                }
                first = false;
                emit_key_value(k, val, level, out);
            }
        }
        Value::Array(a) if !a.is_empty() => {
            let mut first = true;
            for sub in a {
                if !first {
                    indent(level, out);
                }
                first = false;
                out.push_str("- ");
                emit_seq_item(sub, level + 2, out);
            }
        }
        other => {
            out.push_str(&scalar(other, level));
            out.push('\n');
        }
    }
}

fn scalar(v: &Value, level: usize) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => scalar_str(s, level),
        Value::Array(_) => "[]".into(),
        Value::Object(_) => "{}".into(),
    }
}

fn looks_like_non_string(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    matches!(
        l.as_str(),
        "true" | "false" | "yes" | "no" | "on" | "off" | "y" | "n" | "null" | "~" | ".inf" | "-.inf" | "+.inf" | ".nan"
    ) || s.parse::<f64>().is_ok()
        || (l.starts_with("0x") && i64::from_str_radix(&l[2..], 16).is_ok())
        || (l.starts_with("0o") && i64::from_str_radix(&l[2..], 8).is_ok())
}

fn scalar_str(s: &str, level: usize) -> String {
    if s.is_empty() {
        return "''".into();
    }
    if s.contains('\n') {
        // literal block, keep newlines exactly
        let mut out = String::from("|");
        if !s.ends_with('\n') {
            out.push('-');
        } else if s.ends_with("\n\n") {
            out.push('+');
        }
        if s.starts_with(' ') {
            out.push('2');
        }
        for line in s.trim_end_matches('\n').split('\n') {
            out.push('\n');
            if !line.is_empty() {
                for _ in 0..level.max(2) {
                    out.push(' ');
                }
                out.push_str(line);
            }
        }
        return out;
    }
    let needs_quote = looks_like_non_string(s)
        || s.starts_with(|c: char| "-?:,[]{}#&*!|>'\"%@` \t".contains(c))
        || s.ends_with(' ')
        || s.ends_with(':')
        || s.contains(": ")
        || s.contains(" #")
        || s.chars().any(|c| c.is_control());
    if needs_quote {
        if s.chars().any(|c| c.is_control()) {
            return serde_json::to_string(s).unwrap_or_default();
        }
        format!("'{}'", s.replace('\'', "''"))
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn roundtrip() {
        let v = json!([{"manifestVersion": 1, "name": "a-b", "gameVersion": "0", "loaders": [],
            "dependencies": ["x-y-1.0.0"], "versionNumber": {"major": 1, "minor": 0, "patch": 9},
            "description": "Fix: thing's # weird", "enabled": true}]);
        let s = to_string(&v);
        assert!(s.contains("  gameVersion: '0'\n"));
        assert!(s.contains("  dependencies:\n    - x-y-1.0.0\n"));
        assert!(s.contains("  versionNumber:\n    major: 1\n"));
        let back = parse(&s).unwrap();
        assert_eq!(back, v);
    }
    #[test]
    fn multiline() {
        let v = json!({"d": "line1\nline2", "e": "  lead"});
        let back = parse(&to_string(&v)).unwrap();
        assert_eq!(back, v);
    }
}
