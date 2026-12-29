use std::collections::BTreeMap;

use crate::error::CborError;
use crate::json::Value;

pub fn cbor_encode(value: &Value) -> Result<Vec<u8>, CborError> {
    let mut out = Vec::new();
    encode_value(value, &mut out)?;
    Ok(out)
}

fn write_head(out: &mut Vec<u8>, major: u8, argument: u64) {
    if argument < 24 {
        out.push((major << 5) | (argument as u8));
    } else if argument < 256 {
        out.push((major << 5) | 24);
        out.push(argument as u8);
    } else if argument < 65536 {
        out.push((major << 5) | 25);
        out.extend_from_slice(&(argument as u16).to_be_bytes());
    } else if argument < (1u64 << 32) {
        out.push((major << 5) | 26);
        out.extend_from_slice(&(argument as u32).to_be_bytes());
    } else {
        out.push((major << 5) | 27);
        out.extend_from_slice(&argument.to_be_bytes());
    }
}

fn encode_value(value: &Value, out: &mut Vec<u8>) -> Result<(), CborError> {
    match value {
        Value::Null => out.push(0xf6),
        Value::Bool(true) => out.push(0xf5),
        Value::Bool(false) => out.push(0xf4),
        Value::Int(n) => {
            if *n >= 0 {
                write_head(out, 0, *n as u64);
            } else {
                let argument = (-1i128 - (*n as i128)) as u64;
                write_head(out, 1, argument);
            }
        }
        Value::String(s) => {
            let raw = s.as_bytes();
            write_head(out, 3, raw.len() as u64);
            out.extend_from_slice(raw);
        }
        Value::Array(items) => {
            write_head(out, 4, items.len() as u64);
            for item in items {
                encode_value(item, out)?;
            }
        }
        Value::Object(map) => {
            let mut encoded: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
            for (key, item) in map {
                let key_bytes = cbor_encode(&Value::String(key.clone()))?;
                let value_bytes = cbor_encode(item)?;
                encoded.push((key_bytes, value_bytes));
            }
            encoded.sort_by(|a, b| a.0.cmp(&b.0));
            for index in 1..encoded.len() {
                if encoded[index - 1].0 == encoded[index].0 {
                    return Err(CborError("duplicate map key encoding".to_string()));
                }
            }
            write_head(out, 5, encoded.len() as u64);
            for (key, item) in encoded {
                out.extend_from_slice(&key);
                out.extend_from_slice(&item);
            }
        }
    }
    Ok(())
}

pub fn cbor_decode(data: &[u8]) -> Result<Value, CborError> {
    let mut reader = Reader { data, position: 0 };
    let value = decode_item(&mut reader)?;
    if reader.position != data.len() {
        return Err(CborError("trailing bytes after CBOR item".to_string()));
    }
    Ok(value)
}

struct Reader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    fn read(&mut self, count: usize) -> Result<&'a [u8], CborError> {
        let end = self
            .position
            .checked_add(count)
            .ok_or_else(|| CborError("unexpected end of CBOR input".to_string()))?;
        if end > self.data.len() {
            return Err(CborError("unexpected end of CBOR input".to_string()));
        }
        let chunk = &self.data[self.position..end];
        self.position = end;
        Ok(chunk)
    }

    fn head(&mut self) -> Result<(u8, u64), CborError> {
        let initial = self.read(1)?[0];
        let major = initial >> 5;
        let additional = initial & 0x1f;
        let argument = match additional {
            0..=23 => additional as u64,
            24 => {
                let value = self.read(1)?[0] as u64;
                if value < 24 {
                    return Err(CborError(
                        "non-preferred one-byte integer encoding".to_string(),
                    ));
                }
                value
            }
            25 => {
                let raw = self.read(2)?;
                let value = u16::from_be_bytes([raw[0], raw[1]]) as u64;
                if value < 256 {
                    return Err(CborError(
                        "non-preferred two-byte integer encoding".to_string(),
                    ));
                }
                value
            }
            26 => {
                let raw = self.read(4)?;
                let value = u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]) as u64;
                if value < 65536 {
                    return Err(CborError(
                        "non-preferred four-byte integer encoding".to_string(),
                    ));
                }
                value
            }
            27 => {
                let raw = self.read(8)?;
                let value = u64::from_be_bytes([
                    raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
                ]);
                if value < (1u64 << 32) {
                    return Err(CborError(
                        "non-preferred eight-byte integer encoding".to_string(),
                    ));
                }
                value
            }
            28..=30 => {
                return Err(CborError(
                    "reserved additional information value".to_string(),
                ))
            }
            31 => {
                return Err(CborError(
                    "indefinite-length item is not deterministic CBOR".to_string(),
                ))
            }
            _ => unreachable!(),
        };
        Ok((major, argument))
    }
}

fn decode_item(reader: &mut Reader<'_>) -> Result<Value, CborError> {
    let (major, argument) = reader.head()?;
    match major {
        0 => {
            if argument > i64::MAX as u64 {
                return Err(CborError("integer is outside the i64 range".to_string()));
            }
            Ok(Value::Int(argument as i64))
        }
        1 => {
            if argument > i64::MAX as u64 {
                return Err(CborError("integer is outside the i64 range".to_string()));
            }
            let value = (-1i128 - argument as i128) as i64;
            Ok(Value::Int(value))
        }
        2 => Err(CborError(
            "byte strings are not part of TIR schema 0.0.1".to_string(),
        )),
        3 => {
            let length = usize::try_from(argument)
                .map_err(|_| CborError("text string length is out of range".to_string()))?;
            let raw = reader.read(length)?;
            let text = std::str::from_utf8(raw)
                .map_err(|_| CborError("invalid UTF-8 text string".to_string()))?;
            Ok(Value::String(text.to_string()))
        }
        4 => {
            let length = usize::try_from(argument)
                .map_err(|_| CborError("array length is out of range".to_string()))?;
            if length > reader.data.len() - reader.position {
                return Err(CborError("unexpected end of CBOR input".to_string()));
            }
            let mut items = Vec::with_capacity(length);
            for _ in 0..length {
                items.push(decode_item(reader)?);
            }
            Ok(Value::Array(items))
        }
        5 => {
            let length = usize::try_from(argument)
                .map_err(|_| CborError("map length is out of range".to_string()))?;
            if length > (reader.data.len() - reader.position) / 2 {
                return Err(CborError("unexpected end of CBOR input".to_string()));
            }
            let mut map = BTreeMap::new();
            let data = reader.data;
            let mut previous_key: Option<&[u8]> = None;
            for _ in 0..length {
                let start = reader.position;
                let key_value = decode_item(reader)?;
                let end = reader.position;
                let key_bytes = &data[start..end];
                if let Some(previous) = previous_key {
                    if key_bytes <= previous {
                        return Err(CborError(
                            "map keys are not in strict bytewise lexicographic order".to_string(),
                        ));
                    }
                }
                previous_key = Some(key_bytes);
                let key = match key_value {
                    Value::String(s) => s,
                    _ => return Err(CborError("map keys must be text strings".to_string())),
                };
                if map.contains_key(&key) {
                    return Err(CborError("duplicate map key".to_string()));
                }
                let value = decode_item(reader)?;
                map.insert(key, value);
            }
            Ok(Value::Object(map))
        }
        6 => Err(CborError(
            "tags are not part of TIR schema 0.0.1".to_string(),
        )),
        7 => match argument {
            20 => Ok(Value::Bool(false)),
            21 => Ok(Value::Bool(true)),
            22 => Ok(Value::Null),
            _ => Err(CborError(
                "unsupported simple value or floating-point value".to_string(),
            )),
        },
        _ => Err(CborError("unsupported CBOR major type".to_string())),
    }
}
