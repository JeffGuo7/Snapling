//! Reject ambiguous JSON in both imported files and saved catalogs. Plugin
//! schemas only contain strings, unsigned schema numbers, arrays and objects.
use serde_core::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

struct Item<const LIMIT: usize, const KEYS: usize>(Value);

impl<'de, const LIMIT: usize, const KEYS: usize> Deserialize<'de> for Item<LIMIT, KEYS> {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        decoder.deserialize_any(Fields::<LIMIT, KEYS>)
    }
}

struct Fields<const LIMIT: usize, const KEYS: usize>;

impl<'de, const LIMIT: usize, const KEYS: usize> Visitor<'de> for Fields<LIMIT, KEYS> {
    type Value = Item<LIMIT, KEYS>;
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a Snapling plugin field")
    }
    fn visit_str<E: Error>(self, v: &str) -> Result<Self::Value, E> {
        Ok(Item(v.into()))
    }
    fn visit_u64<E: Error>(self, v: u64) -> Result<Self::Value, E> {
        Ok(Item(v.into()))
    }
    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Self::Value, S::Error> {
        let mut values = Vec::new();
        while let Some(Item(value)) = seq.next_element::<Self::Value>()? {
            if values.len() >= LIMIT {
                return Err(S::Error::custom("too many entries"));
            }
            values.push(value);
        }
        Ok(Item(Value::Array(values)))
    }
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
        let mut fields = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if fields.len() >= KEYS || fields.contains_key(&key) {
                return Err(M::Error::custom("unexpected or duplicate plugin field"));
            }
            let Item(value) = map.next_value::<Self::Value>()?;
            fields.insert(key, value);
        }
        Ok(Item(Value::Object(fields)))
    }
}

pub fn decode(bytes: &[u8]) -> serde_json::Result<Value> {
    serde_json::from_slice::<Item<128, 16>>(bytes).map(|item| item.0)
}

pub fn decode_index(bytes: &[u8]) -> serde_json::Result<Value> {
    serde_json::from_slice::<Item<512, 32>>(bytes).map(|item| item.0)
}
