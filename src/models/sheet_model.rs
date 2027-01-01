use indexmap::IndexMap;
use serde_derive::Serialize;
use serde_json::{Map, Value};

#[derive(Serialize)]
pub struct SheetModel {
    pub range: String,
    pub values: IndexMap<String, Map<String, Value>>,
}
