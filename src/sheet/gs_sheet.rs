use crate::sheet_model::SheetModel;
use crate::{cli_args::gs_args::GetArgs, sheet::google_sheet};
use anyhow::{Context, Result};
use google_sheets4::Sheets;
use hyper::client::HttpConnector;
use hyper_rustls::HttpsConnector;
use serde_json::Value;
use std::collections::HashMap;

pub async fn get(
    hub: &Sheets<HttpsConnector<HttpConnector>>,
    sheet_id: &str,
    sheet_name: &str,
    args: GetArgs,
) -> Result<String> {
    let range = args.range.as_deref().unwrap_or("A:ZZZ");
    let response =
        google_sheet::fetch(hub, sheet_id, format!("{}!{}", sheet_name, range).as_str()).await?;
    let range = response.range.unwrap_or_else(String::new);
    
    let sheet_model = SheetModel {
        range,
        values: process_sheet_data(response.values),
    };

    let serialized_sheet_model =
        serde_json::to_string(&sheet_model).with_context(|| "Could not serialize sheet data")?;

    Ok(serialized_sheet_model)
}

fn process_sheet_data(raw_values: Option<Vec<Vec<Value>>>) -> Vec<HashMap<String, String>> {
    let mut values: Vec<HashMap<String, String>> = vec![];

    match raw_values {
        None => { /*no-op*/ }
        Some(raw_values) => {
            if raw_values.len() > 0 {
                let mut headers = raw_values[0].clone();

                // Remove empty items
                headers.retain(|x| {
                    if let Value::String(v) = x {
                        return !v.is_empty();
                    }
                    false
                });

                for (index, raw_value) in raw_values.iter().enumerate() {
                    // The first row contains the headers; so it can be skipped
                    if index == 0 {
                        continue;
                    }

                    let mut map = HashMap::<String, String>::new();
                    for i in 0..headers.len() {
                        let key = if let Value::String(v) = &headers[i] {
                            v.clone()
                        } else {
                            "".to_string()
                        };

                        let value = if let Value::String(v) = &raw_value[i] {
                            v.clone()
                        } else {
                            "".to_string()
                        };

                        map.insert(key, value);
                    }
                    values.push(map);
                }
            }
        }
    }

    values
}
