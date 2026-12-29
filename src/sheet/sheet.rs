use anyhow::{Context, Result};
use google_sheets4 as sheets4;

use hyper::client::HttpConnector;
use hyper::Client;
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use serde_json::{Map, Value};
use sheets4::{oauth2, oauth2::ServiceAccountAuthenticator, Sheets};

use crate::{
    cli_args::gs_args::GetArgs,
    sheet_model::SheetModel,
    utils::column_util::{column_name_to_index, index_to_column_name},
};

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
            .add_scope("https://www.googleapis.com/auth/spreadsheets")
            .doit()
            .await
            .with_context(|| "Could not fetch data")?;

        let range = response.range.unwrap_or_else(String::new);
        let sheet_model = SheetModel {
            range: range.clone(),
            values: process_sheet_data(&range, response.values)?,
        };

        let serialized_sheet_model = serde_json::to_string(&sheet_model)
            .with_context(|| "Could not serialize sheet data")?;

        Ok(serialized_sheet_model)
    }
}

fn process_sheet_data(
    range: &str,
    raw_values: Option<Vec<Vec<Value>>>,
) -> Result<Vec<Map<String, Value>>> {
    let mut values: Vec<Map<String, Value>> = vec![];

    match raw_values {
        None => { /*no-op*/ }
        Some(raw_values) => {
            let max_length = raw_values.iter().map(|row| row.len()).max().unwrap_or(0);
            let index_padding = column_name_to_index(range).context("Could not parse the range")?;

            for rows in raw_values {
                let mut map = Map::<String, Value>::new();
                for i in 0..max_length {
                    let cell_value = rows.get(i).and_then(|v| v.as_str()).unwrap_or("");
                    let column_name = index_to_column_name((i as u32) + index_padding);
                    map.insert(column_name, Value::String(cell_value.to_string()));
                }
                values.push(map);
            }
        }
    }

    Ok(values)
}
