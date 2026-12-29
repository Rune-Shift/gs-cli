use std::collections::HashMap;

use anyhow::{Context, Result};
use google_sheets4 as sheets4;

use hyper::client::HttpConnector;
use hyper::Client;
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use serde_json::Value;
use sheets4::{oauth2, oauth2::ServiceAccountAuthenticator, Sheets};

use crate::{cli_args::gs_args::GetArgs, sheet_model::SheetModel};

pub struct Sheet {
    pub id: String,
    pub name: String,
    pub client: Sheets<HttpsConnector<HttpConnector>>,
}

impl Sheet {
    pub async fn with_service_account(id: &str, name: &str, credential: &str) -> Result<Sheet> {
        let credentials = oauth2::read_service_account_key(credential)
            .await
            .with_context(|| "Cannot read credentials, an error occurred")?;

        let authorization = ServiceAccountAuthenticator::builder(credentials)
            .build()
            .await
            .with_context(|| "There was an error trying to build connection with authenticator")?;

        let connector = HttpsConnectorBuilder::new()
            .with_native_roots()
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .build();

        Ok(Sheet {
            id: id.to_string(),
            name: name.to_string(),
            client: Sheets::new(Client::builder().build(connector), authorization),
        })
    }

    pub async fn get(self: Self, args: GetArgs) -> Result<String> {
        let range = args.range.as_deref().unwrap_or("A:ZZZ");
        let range = format!("{}!{}", self.name, range);

        let (_, response) = self
            .client
            .spreadsheets()
            .values_get(&self.id, &range)
            .doit()
            .await
            .with_context(|| "Could not fetch data")?;

        let range = response.range.unwrap_or_else(String::new);

        let sheet_model = SheetModel {
            range,
            values: Self::process_sheet_data(response.values),
        };

        let serialized_sheet_model = serde_json::to_string(&sheet_model)
            .with_context(|| "Could not serialize sheet data")?;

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
}
