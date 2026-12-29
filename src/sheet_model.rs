use serde_derive::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Serialize, Deserialize)]
pub struct SheetModel {
    pub range: String,
    pub values: Vec<Map<String, Value>>,
}
