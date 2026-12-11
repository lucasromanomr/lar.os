//! A small CBOR reader (RFC 8949) for what WebAuthn sends: maps, arrays, integers, byte and
//! text strings, booleans. Indefinite lengths, floats and tags are refused.

use crate::Error;

/// One decoded CBOR value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Unsigned or negative integer.
    Int(i128),
    /// Byte string.
    Bytes(Vec<u8>),
    /// UTF-8 text string.
    Text(String),
    /// Array.
    Array(Vec<Value>),
    /// Map, in the order sent.
    Map(Vec<(Value, Value)>),
    /// `true` or `false`.
    Bool(bool),
    /// `null`.
    Null,
}

impl Value {
    /// The value under an integer key of a map.
    pub fn int_key(&self, key: i128) -> Option<&Value> {
        self.entries()
            .find(|(k, _)| *k == &Value::Int(key))
            .map(|(_, v)| v)
    }

    /// The value under a text key of a map.
    pub fn text_key(&self, key: &str) -> Option<&Value> {
        self.entries()
            .find(|(k, _)| matches!(k, Value::Text(t) if t == key))
            .map(|(_, v)| v)
    }

    fn entries(&self) -> impl Iterator<Item = (&Value, &Value)> {
        let map: &[(Value, Value)] = match self {
            Value::Map(m) => m,
            _ => &[],
        };
        map.iter().map(|(k, v)| (k, v))
    }

    /// The bytes of a byte string.
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Value::Bytes(b) => Some(b),
            _ => None,
        }
    }

    /// The integer.
    pub fn as_int(&self) -> Option<i128> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }
}

/// Deepest nesting accepted; WebAuthn structures need three levels.
const MAX_DEPTH: usize = 8;

/// Reads one value from the front of `input`; returns it and the number of bytes it used.
pub fn decode(input: &[u8]) -> Result<(Value, usize), Error> {
    let mut reader = Reader { input, pos: 0 };
    let value = reader.value(0)?;
    Ok((value, reader.pos))
}

struct Reader<'a> {
    input: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], Error> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|e| *e <= self.input.len())
            .ok_or(Error::Cbor)?;
        let bytes = &self.input[self.pos..end];
        self.pos = end;
        Ok(bytes)
    }

    fn argument(&mut self, info: u8) -> Result<u64, Error> {
        Ok(match info {
            0..=23 => u64::from(info),
            24 => u64::from(self.take(1)?[0]),
            25 => u64::from(u16::from_be_bytes(
                self.take(2)?.try_into().map_err(|_| Error::Cbor)?,
            )),
            26 => u64::from(u32::from_be_bytes(
                self.take(4)?.try_into().map_err(|_| Error::Cbor)?,
            )),
            27 => u64::from_be_bytes(self.take(8)?.try_into().map_err(|_| Error::Cbor)?),
            _ => return Err(Error::Cbor),
        })
    }

    fn len(&mut self, info: u8) -> Result<usize, Error> {
        let len = usize::try_from(self.argument(info)?).map_err(|_| Error::Cbor)?;
        // Every item takes at least one byte, so a longer count is a lie.
        if len > self.input.len() - self.pos {
            return Err(Error::Cbor);
        }
        Ok(len)
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        if depth > MAX_DEPTH {
            return Err(Error::Cbor);
        }
        let head = self.take(1)?[0];
        let (major, info) = (head >> 5, head & 0x1f);
        Ok(match major {
            0 => Value::Int(i128::from(self.argument(info)?)),
            1 => Value::Int(-1 - i128::from(self.argument(info)?)),
            2 => {
                let len = self.len(info)?;
                Value::Bytes(self.take(len)?.to_vec())
            }
            3 => {
                let len = self.len(info)?;
                let text = std::str::from_utf8(self.take(len)?).map_err(|_| Error::Cbor)?;
                Value::Text(text.to_owned())
            }
            4 => {
                let len = self.len(info)?;
                Value::Array(
                    (0..len)
                        .map(|_| self.value(depth + 1))
                        .collect::<Result<_, _>>()?,
                )
            }
            5 => {
                let len = self.len(info)?;
                let mut map = Vec::with_capacity(len);
                for _ in 0..len {
                    let key = self.value(depth + 1)?;
                    map.push((key, self.value(depth + 1)?));
                }
                Value::Map(map)
            }
            7 => match info {
                20 => Value::Bool(false),
                21 => Value::Bool(true),
                22 => Value::Null,
                _ => return Err(Error::Cbor),
            },
            _ => return Err(Error::Cbor),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_cose_like_map() {
        // {1: 2, 3: -7, -1: 1, -2: h'0102', "fmt": "none"}
        let bytes = [
            0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x21, 0x42, 0x01, 0x02, 0x63, b'f', b'm', b't', 0x64,
            b'n', b'o', b'n', b'e',
        ];
        let (value, used) = decode(&bytes).unwrap();
        assert_eq!(used, bytes.len());
        assert_eq!(value.int_key(3), Some(&Value::Int(-7)));
        assert_eq!(value.int_key(-2).and_then(Value::as_bytes), Some(&[1u8, 2][..]));
        assert_eq!(value.text_key("fmt"), Some(&Value::Text("none".into())));
    }

    #[test]
    fn refuses_truncated_or_lying_input() {
        assert!(decode(&[0x42, 0x01]).is_err());
        assert!(decode(&[0x9b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]).is_err());
        assert!(decode(&[0x5f]).is_err());
        let deep = [0x81u8; 20];
        assert!(decode(&deep).is_err());
    }
}
