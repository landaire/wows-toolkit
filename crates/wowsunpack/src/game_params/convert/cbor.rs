use std::io::Read;
use std::io::Write;

use ciborium::value::Value as CborValue;

use crate::error::ConversionFormat;
use crate::error::GameDataError;
use crate::error::PickleKind;

fn unconvertible(kind: PickleKind) -> GameDataError {
    GameDataError::UnconvertiblePickle { kind, format: ConversionFormat::Cbor }
}

fn hashable_pickle_to_cbor(pickled: pickled::HashableValue) -> Result<CborValue, GameDataError> {
    let cbor = match pickled {
        pickled::HashableValue::None => CborValue::Null,
        pickled::HashableValue::Bool(v) => CborValue::Bool(v),
        pickled::HashableValue::I64(v) => CborValue::Integer(v.into()),
        pickled::HashableValue::Int(_) => return Err(unconvertible(PickleKind::BigInteger)),
        pickled::HashableValue::F64(v) => CborValue::Float(v),
        pickled::HashableValue::Bytes(v) => CborValue::Bytes(v.into_raw_or_cloned()),
        pickled::HashableValue::String(v) => CborValue::Text(v.into_raw_or_cloned()),
        pickled::HashableValue::Tuple(v) => {
            CborValue::Array(v.into_raw_or_cloned().into_iter().map(hashable_pickle_to_cbor).collect::<Result<_, _>>()?)
        }
        pickled::HashableValue::FrozenSet(v) => {
            CborValue::Array(v.into_raw_or_cloned().into_iter().map(hashable_pickle_to_cbor).collect::<Result<_, _>>()?)
        }
        _ => return Err(unconvertible(PickleKind::Unknown)),
    };

    Ok(cbor)
}

pub fn pickle_to_cbor(pickled: pickled::Value) -> Result<CborValue, GameDataError> {
    let cbor = match pickled {
        pickled::Value::None => CborValue::Null,
        pickled::Value::Bool(v) => CborValue::Bool(v),
        pickled::Value::I64(v) => CborValue::Integer(v.into()),
        pickled::Value::Int(_) => return Err(unconvertible(PickleKind::BigInteger)),
        pickled::Value::F64(v) => CborValue::Float(v),
        pickled::Value::Bytes(v) => CborValue::Bytes(v.into_raw_or_cloned()),
        pickled::Value::String(v) => CborValue::Text(v.into_raw_or_cloned()),
        pickled::Value::List(v) => {
            CborValue::Array(v.into_raw_or_cloned().into_iter().map(pickle_to_cbor).collect::<Result<_, _>>()?)
        }
        pickled::Value::Tuple(v) => {
            CborValue::Array(v.into_raw_or_cloned().into_iter().map(pickle_to_cbor).collect::<Result<_, _>>()?)
        }
        pickled::Value::Set(v) => {
            CborValue::Array(v.into_raw_or_cloned().into_iter().map(hashable_pickle_to_cbor).collect::<Result<_, _>>()?)
        }
        pickled::Value::FrozenSet(v) => {
            CborValue::Array(v.into_raw_or_cloned().into_iter().map(hashable_pickle_to_cbor).collect::<Result<_, _>>()?)
        }
        pickled::Value::Dict(v) => {
            use std::collections::BTreeMap;

            // Dedup colliding string keys (last write wins) and keep a stable,
            // lexically-sorted key order, matching the previous BTreeMap-based
            // encoding. ciborium's `Value::Map` is a plain Vec and does neither
            // on its own, so we collect into a BTreeMap first.
            let v = v.into_raw_or_cloned();
            let mut map: BTreeMap<String, CborValue> = BTreeMap::new();
            for (key, value) in &v {
                let string_key = match hashable_pickle_to_cbor(key.clone())? {
                    CborValue::Integer(num) => i128::from(num).to_string(),
                    CborValue::Text(s) => s,
                    // Keys are written as text; tuple and other keys are left out.
                    _ => continue,
                };

                map.insert(string_key, pickle_to_cbor(value.clone())?);
            }

            CborValue::Map(map.into_iter().map(|(k, value)| (CborValue::Text(k), value)).collect())
        }
        pickled::Value::Object(ref o) => pickle_to_cbor(o.inner().__reduce__().state_or_none())?,
        // Recursive back-edge: no finite serialization, emit null.
        pickled::Value::Weak(_) => CborValue::Null,
        _ => return Err(unconvertible(PickleKind::Unknown)),
    };

    Ok(cbor)
}

pub fn read_game_params_as_cbor<W: Write>(vfs: &vfs::VfsPath, writer: &mut W) -> Result<(), GameDataError> {
    use super::game_params_to_pickle;

    let mut game_params_data = Vec::new();
    vfs.join("content/GameParams.data")?.open_file()?.read_to_end(&mut game_params_data)?;

    let decoded = game_params_to_pickle(game_params_data)?;

    let converted = if let pickled::Value::List(list) = decoded {
        pickle_to_cbor(list.into_raw_or_cloned().into_iter().next().unwrap())?
    } else {
        return Err(GameDataError::InvalidGameParamsData);
    };

    Ok(ciborium::into_writer(&converted, writer)?)
}
