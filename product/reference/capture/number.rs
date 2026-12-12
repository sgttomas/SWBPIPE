// Only Rust callers can supply a non-finite f64. Preserve the actual bits
// rather than serde_json's null. Restore the float *before* the historical
// request type's Deserialize visits that field. All ordinary leaves use
// serde_json's deserializer directly.
use serde::de::{value, Deserialize, Deserializer, IntoDeserializer, Visitor};
use serde_json::{Error, Value};

pub fn serialize<S: serde::Serializer>(x: &f64, s: S) -> Result<S::Ok, S::Error> {
    if x.is_finite() {
        return s.serialize_f64(*x);
    }
    use serde::Serialize;
    serde_json::json!({"$binary64": format!("{:016x}", x.to_bits())}).serialize(s)
}

struct Input(Value);

impl<'de> IntoDeserializer<'de, Error> for Input {
    type Deserializer = Self;
    fn into_deserializer(self) -> Self {
        self
    }
}

impl<'de> Deserializer<'de> for Input {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.0 {
            Value::Object(map) if map.len() == 1 && map.contains_key("$binary64") => {
                let bits = u64::from_str_radix(map["$binary64"].as_str().unwrap(), 16).unwrap();
                let number = f64::from_bits(bits);
                assert!(!number.is_finite());
                visitor.visit_f64(number)
            }
            Value::Object(map) => visitor.visit_map(value::MapDeserializer::new(
                map.into_iter().map(|(k, v)| (k, Input(v))),
            )),
            Value::Array(seq) => visitor.visit_seq(value::SeqDeserializer::new(
                seq.into_iter().map(Input),
            )),
            simple => simple.deserialize_any(visitor),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        if self.0.is_null() { visitor.visit_none() } else { visitor.visit_some(self) }
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self, name: &'static str, variants: &'static [&'static str], visitor: V,
    ) -> Result<V::Value, Error> {
        self.0.deserialize_enum(name, variants, visitor)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string bytes byte_buf
        unit unit_struct newtype_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

pub fn read<T: for<'de> Deserialize<'de>>(wire: Value) -> Result<T, Error> {
    T::deserialize(Input(wire))
}
