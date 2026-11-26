//! Stringified NBT (SNBT) parser & formatter compatible with both Java and Bedrock NBT trees.

use std::collections::BTreeMap;

use crate::nbt::{NbtTag, NbtValue};
use crate::{BedrockError, BedrockResult};

const MAX_SNBT_DEPTH: usize = 512;

pub fn format_snbt(val: &NbtValue) -> String {
    let mut out = String::new();
    write_snbt(val, &mut out);
    out
}

fn write_snbt(val: &NbtValue, out: &mut String) {
    match val {
        NbtValue::Byte(v) => out.push_str(&format!("{v}b")),
        NbtValue::Short(v) => out.push_str(&format!("{v}s")),
        NbtValue::Int(v) => out.push_str(&v.to_string()),
        NbtValue::Long(v) => out.push_str(&format!("{v}L")),
        NbtValue::Float(v) => {
            if v.is_finite() {
                if v.fract() == 0.0 {
                    out.push_str(&format!("{v:.1}f"));
                } else {
                    out.push_str(&format!("{v}f"));
                }
            } else {
                out.push_str("0.0f");
            }
        }
        NbtValue::Double(v) => {
            if v.is_finite() {
                if v.fract() == 0.0 {
                    out.push_str(&format!("{v:.1}d"));
                } else {
                    out.push_str(&format!("{v}d"));
                }
            } else {
                out.push_str("0.0d");
            }
        }
        NbtValue::String(s) => write_quoted_str(s, out),
        NbtValue::ByteArray(v) => {
            out.push_str("[B;");
            for (i, b) in v.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&format!("{b}b"));
            }
            out.push(']');
        }
        NbtValue::IntArray(v) => {
            out.push_str("[I;");
            for (i, n) in v.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&n.to_string());
            }
            out.push(']');
        }
        NbtValue::LongArray(v) => {
            out.push_str("[L;");
            for (i, n) in v.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&format!("{n}L"));
            }
            out.push(']');
        }
        NbtValue::List { items, .. } => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_snbt(item, out);
            }
            out.push(']');
        }
        NbtValue::Compound(map) => {
            out.push('{');
            for (i, (k, v)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if is_simple_unquoted_key(k) {
                    out.push_str(k);
                } else {
                    write_quoted_str(k, out);
                }
                out.push(':');
                write_snbt(v, out);
            }
            out.push('}');
        }
    }
}

fn is_simple_unquoted_key(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'+'))
}

fn write_quoted_str(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn parse_snbt(input: &str) -> BedrockResult<NbtValue> {
    let mut parser = SnbtParser::new(input);
    parser.skip_ws();
    let val = parser.parse_value(0)?;
    parser.skip_ws();
    if !parser.is_eof() {
        return Err(BedrockError::Nbt(format!(
            "unexpected trailing SNBT at offset {}",
            parser.pos
        )));
    }
    Ok(val)
}

struct SnbtParser<'a> {
    bytes: &'a [u8],
    src: &'a str,
    pos: usize,
}

impl<'a> SnbtParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            src,
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self, depth: usize) -> BedrockResult<NbtValue> {
        if depth > MAX_SNBT_DEPTH {
            return Err(BedrockError::Nbt("SNBT nesting exceeds max depth".into()));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_compound(depth + 1),
            Some(b'[') => self.parse_list_or_array(depth + 1),
            Some(b'"' | b'\'') => Ok(NbtValue::String(self.parse_quoted_string()?)),
            Some(_) => self.parse_primitive_or_unquoted(),
            None => Err(BedrockError::Nbt("unexpected end of SNBT input".into())),
        }
    }

    fn parse_compound(&mut self, depth: usize) -> BedrockResult<NbtValue> {
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(b'}') {
                self.pos += 1;
                break;
            }
            let key = match self.peek() {
                Some(b'"' | b'\'') => self.parse_quoted_string()?,
                Some(_) => self.parse_unquoted_token()?,
                None => return Err(BedrockError::Nbt("unterminated SNBT compound".into())),
            };
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(BedrockError::Nbt(format!(
                    "expected ':' after key '{key}' at offset {}",
                    self.pos
                )));
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    return Err(BedrockError::Nbt(format!(
                        "expected ',' or '}}' in compound at offset {}",
                        self.pos
                    )));
                }
            }
        }
        Ok(NbtValue::Compound(map))
    }

    fn parse_list_or_array(&mut self, depth: usize) -> BedrockResult<NbtValue> {
        self.pos += 1; // '['
        self.skip_ws();

        // Check typed array header [B; / [I; / [L;
        if let Some(&prefix) = self.bytes.get(self.pos) {
            if self.bytes.get(self.pos + 1) == Some(&b';')
                && matches!(prefix, b'B' | b'I' | b'L' | b'b' | b'i' | b'l')
            {
                self.pos += 2;
                return self.parse_typed_array(prefix.to_ascii_uppercase(), depth);
            }
        }

        let mut items = Vec::new();
        let mut list_tag = NbtTag::End;
        loop {
            self.skip_ws();
            if self.peek() == Some(b']') {
                self.pos += 1;
                break;
            }
            let item = self.parse_value(depth)?;
            if items.is_empty() {
                list_tag = item.tag();
            } else if item.tag() != list_tag {
                return Err(BedrockError::Nbt(format!(
                    "heterogeneous SNBT list: expected {}, got {}",
                    list_tag.label(),
                    item.tag().label()
                )));
            }
            items.push(item);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    return Err(BedrockError::Nbt(format!(
                        "expected ',' or ']' in list at offset {}",
                        self.pos
                    )));
                }
            }
        }
        Ok(NbtValue::List {
            tag_type: list_tag,
            items,
        })
    }

    fn parse_typed_array(&mut self, kind: u8, depth: usize) -> BedrockResult<NbtValue> {
        let mut bytes_out = Vec::new();
        let mut ints_out = Vec::new();
        let mut longs_out = Vec::new();

        loop {
            self.skip_ws();
            if self.peek() == Some(b']') {
                self.pos += 1;
                break;
            }
            let val = self.parse_value(depth)?;
            match (kind, val) {
                (b'B', NbtValue::Byte(v)) => bytes_out.push(v),
                (b'B', NbtValue::Int(v)) => {
                    let b = i8::try_from(v)
                        .map_err(|_| BedrockError::Nbt("ByteArray item out of i8 range".into()))?;
                    bytes_out.push(b);
                }
                (b'I', NbtValue::Int(v)) => ints_out.push(v),
                (b'L', NbtValue::Long(v)) => longs_out.push(v),
                (b'L', NbtValue::Int(v)) => longs_out.push(i64::from(v)),
                (_, other) => {
                    return Err(BedrockError::Nbt(format!(
                        "invalid element {} for [{} array",
                        other.tag().label(),
                        kind as char
                    )));
                }
            }
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    return Err(BedrockError::Nbt(format!(
                        "expected ',' or ']' in typed array at offset {}",
                        self.pos
                    )));
                }
            }
        }

        Ok(match kind {
            b'B' => NbtValue::ByteArray(bytes_out),
            b'I' => NbtValue::IntArray(ints_out),
            b'L' => NbtValue::LongArray(longs_out),
            _ => unreachable!(),
        })
    }

    fn parse_quoted_string(&mut self) -> BedrockResult<String> {
        let quote = self.bytes[self.pos];
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == quote {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                if self.pos >= self.bytes.len() {
                    return Err(BedrockError::Nbt("unterminated escape in SNBT string".into()));
                }
                match self.bytes[self.pos] {
                    b'n' => {
                        out.push('\n');
                        self.pos += 1;
                    }
                    b'r' => {
                        out.push('\r');
                        self.pos += 1;
                    }
                    b't' => {
                        out.push('\t');
                        self.pos += 1;
                    }
                    b'\\' | b'"' | b'\'' => {
                        out.push(self.bytes[self.pos] as char);
                        self.pos += 1;
                    }
                    other => {
                        out.push(other as char);
                        self.pos += 1;
                    }
                }
                continue;
            }
            let ch = self.src[self.pos..]
                .chars()
                .next()
                .ok_or_else(|| BedrockError::Nbt("invalid UTF-8 in SNBT string".into()))?;
            out.push(ch);
            self.pos += ch.len_utf8();
        }
        Err(BedrockError::Nbt("unterminated SNBT string".into()))
    }

    fn parse_unquoted_token(&mut self) -> BedrockResult<String> {
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'+') {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(BedrockError::Nbt(format!(
                "unexpected character '{}' in SNBT at offset {}",
                self.bytes[self.pos] as char, self.pos
            )));
        }
        Ok(self.src[start..self.pos].to_string())
    }

    fn parse_primitive_or_unquoted(&mut self) -> BedrockResult<NbtValue> {
        let token = self.parse_unquoted_token()?;
        if token.eq_ignore_ascii_case("true") {
            return Ok(NbtValue::Byte(1));
        }
        if token.eq_ignore_ascii_case("false") {
            return Ok(NbtValue::Byte(0));
        }

        if let Some(num) = token.strip_suffix(['b', 'B']) {
            if let Ok(v) = num.parse::<i8>() {
                return Ok(NbtValue::Byte(v));
            }
        }
        if let Some(num) = token.strip_suffix(['s', 'S']) {
            if let Ok(v) = num.parse::<i16>() {
                return Ok(NbtValue::Short(v));
            }
        }
        if let Some(num) = token.strip_suffix(['l', 'L']) {
            if let Ok(v) = num.parse::<i64>() {
                return Ok(NbtValue::Long(v));
            }
        }
        if let Some(num) = token.strip_suffix(['f', 'F']) {
            if let Ok(v) = num.parse::<f32>() {
                return Ok(NbtValue::Float(v));
            }
        }
        if let Some(num) = token.strip_suffix(['d', 'D']) {
            if let Ok(v) = num.parse::<f64>() {
                return Ok(NbtValue::Double(v));
            }
        }
        if (token.contains('.') || token.contains('e') || token.contains('E'))
            && !token.eq_ignore_ascii_case("nan")
            && !token.eq_ignore_ascii_case("inf")
        {
            if let Ok(v) = token.parse::<f64>() {
                return Ok(NbtValue::Double(v));
            }
        }
        if let Ok(v) = token.parse::<i32>() {
            return Ok(NbtValue::Int(v));
        }

        Ok(NbtValue::String(token))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_all_nbt_types_via_snbt() {
        let compound = NbtValue::Compound(BTreeMap::from([
            ("byteVal".into(), NbtValue::Byte(-5)),
            ("shortVal".into(), NbtValue::Short(32000)),
            ("intVal".into(), NbtValue::Int(123456)),
            ("longVal".into(), NbtValue::Long(9876543210123)),
            ("floatVal".into(), NbtValue::Float(1.5)),
            ("doubleVal".into(), NbtValue::Double(64.25)),
            ("strVal".into(), NbtValue::String("hello \"world\"\nline2".into())),
            ("byteArr".into(), NbtValue::ByteArray(vec![1, -2, 127])),
            ("intArr".into(), NbtValue::IntArray(vec![10, -20, 30])),
            ("longArr".into(), NbtValue::LongArray(vec![100, -200])),
            (
                "listVal".into(),
                NbtValue::List {
                    tag_type: NbtTag::String,
                    items: vec![NbtValue::String("a".into()), NbtValue::String("b".into())],
                },
            ),
        ]));

        let text = format_snbt(&compound);
        let parsed = parse_snbt(&text).unwrap();
        assert_eq!(parsed, compound);

        assert_eq!(parse_snbt("true").unwrap(), NbtValue::Byte(1));
        assert_eq!(parse_snbt("{foo: 1b, \"bar baz\": [I; 1, 2]}").unwrap(), NbtValue::Compound(BTreeMap::from([
            ("foo".into(), NbtValue::Byte(1)),
            ("bar baz".into(), NbtValue::IntArray(vec![1, 2])),
        ])));
    }
}
