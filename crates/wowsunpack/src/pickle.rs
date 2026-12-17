//! Reading the pickles the game client writes, and writing them back out.

use std::io::Cursor;
use std::io::Read;

use pickled::DeOptions;
use pickled::Deserializer;
use pickled::HashableValue;
use pickled::Value;
#[cfg(feature = "serde")]
use serde::Serialize;
#[cfg(feature = "serde")]
use serde::Serializer;

/// Serializes a [`Value`] with every dict key written as a string, for formats
/// such as JSON whose map keys must be strings. Entries whose key has no
/// [`string_key`] form are left out.
#[cfg(feature = "serde")]
pub struct StringKeyed<'a>(pub &'a Value);

#[cfg(feature = "serde")]
impl Serialize for StringKeyed<'_> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self.0 {
            Value::List(list) => serializer.collect_seq(list.inner().iter().map(StringKeyed)),
            Value::Tuple(tuple) => serializer.collect_seq(tuple.inner().iter().map(StringKeyed)),
            Value::Dict(dict) => {
                let dict = dict.inner();
                let entries: Vec<(String, StringKeyed<'_>)> =
                    dict.iter().filter_map(|(key, value)| Some((string_key(key)?, StringKeyed(value)))).collect();
                serializer.collect_map(entries)
            }
            Value::Object(object) => StringKeyed(&object.inner().__reduce__().state_or_none()).serialize(serializer),
            other => other.serialize(serializer),
        }
    }
}

/// The string form of a dict key: strings as themselves, scalars as Python
/// would print them. Tuples, frozensets and bytes have none.
pub fn string_key(key: &HashableValue) -> Option<String> {
    match key {
        HashableValue::String(text) => Some(text.inner().clone()),
        HashableValue::None => Some("null".to_string()),
        HashableValue::Bool(flag) => Some(flag.to_string()),
        HashableValue::I64(number) => Some(number.to_string()),
        HashableValue::Int(number) => Some(number.to_string()),
        HashableValue::F64(number) => {
            let mut text = number.to_string();
            if !text.contains('.') {
                text.push_str(".0");
            }
            Some(text)
        }
        _ => None,
    }
}

/// Decodes one pickle from `reader`, dropping dict entries and set items whose
/// key has no hashable form instead of failing the whole value.
///
/// Dropped entries are logged at debug level.
pub fn value_from_reader<R: Read>(reader: R, options: DeOptions) -> Result<Value, pickled::Error> {
    let mut deserializer = Deserializer::new(reader, options.drop_unhashable_keys());
    let value = deserializer.deserialize_value()?;
    deserializer.end()?;

    for entry in deserializer.dropped_entries() {
        tracing::debug!(key = ?entry.key, value = ?entry.value, "dropped pickle entry with an unhashable key");
    }

    Ok(value)
}

/// [`value_from_reader`] over a byte slice.
pub fn value_from_slice(bytes: &[u8], options: DeOptions) -> Result<Value, pickled::Error> {
    value_from_reader(Cursor::new(bytes), options)
}

#[cfg(all(test, feature = "json"))]
mod tests {
    use pickled::value::Shared;

    use super::*;

    #[test]
    fn string_keyed_json_writes_scalar_keys_as_strings_and_leaves_out_tuple_keys() {
        let tuple_key = HashableValue::Tuple(vec![HashableValue::F64(0.3), HashableValue::F64(0.6)].into());
        let dict: pickled::Dict = [
            (HashableValue::String("name".to_string().into()), Value::I64(1)),
            (HashableValue::I64(7), Value::I64(2)),
            (HashableValue::F64(2.0), Value::I64(3)),
            (tuple_key, Value::I64(4)),
        ]
        .into_iter()
        .collect();

        let json = serde_json::to_string(&StringKeyed(&Value::Dict(Shared::new(dict)))).unwrap();

        assert_eq!(json, r#"{"name":1,"7":2,"2.0":3}"#);
    }
}
