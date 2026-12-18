/// `Value::Number`: a finite number as a JSON number, NaN and the infinities as text.
pub(crate) mod number {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
        if v.is_finite() { s.serialize_f64(*v) } else { s.serialize_str(if v.is_nan() { "NaN" } else if *v > 0. { "inf" } else { "-inf" }) }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum N { F(f64), S(String) }
        Ok(match N::deserialize(d)? { N::F(f) => f, N::S(s) => match s.as_str() { "inf" => f64::INFINITY, "-inf" => f64::NEG_INFINITY, _ => f64::NAN } })
    }
}
