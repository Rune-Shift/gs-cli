use std::collections::HashMap;

use anyhow::{anyhow, Context, Result};
use google_sheets4::{self as sheets4, api::ValueRange};

use hyper::client::HttpConnector;
use hyper::Client;
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use serde_json::{Map, Value};
use sheets4::{oauth2, oauth2::ServiceAccountAuthenticator, Sheets};

use crate::{
    cli_args::gs_args::{GetArgs, PostArgs},
    sheet_model::SheetModel,
    utils::column_util::{column_range_to_index, column_to_index, index_to_column_name},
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

    pub async fn get(self: &Self, args: GetArgs) -> Result<String> {
        let range = args.range.as_deref().unwrap_or("A:ZZZ");
        let filters = process_filter_data(args.filter)?;

        guard_filters(range, &filters)?;

        let (_, response) = self
            .client
            .spreadsheets()
            .values_get(&self.id, &format!("{}!{}", self.name, range))
            .add_scope("https://www.googleapis.com/auth/spreadsheets")
            .doit()
            .await
            .with_context(|| "Could not fetch data")?;

        let response_range = response.range.unwrap_or_else(String::new);

        let processed_data = process_sheet_data(&response_range, response.values)?;

        let sheet_model = SheetModel {
            range: response_range.clone(),
            values: filter_sheet_data(processed_data, filters),
        };

        let serialized_sheet_model = serde_json::to_string(&sheet_model)
            .with_context(|| "Could not serialize sheet data")?;

        Ok(serialized_sheet_model)
    }

    pub async fn post(self: &Self, args: PostArgs) -> Result<String> {
        let mut data: Vec<Vec<Value>> = Vec::new();

        for arg_data in args.data {
            let row: Vec<Value> = serde_json::from_str::<Vec<String>>(&arg_data)
                .with_context(|| {
                    format!(
                        "Invalid --data {}, format should be --data '[\"<data>\", \"<data>\"]'",
                        arg_data,
                    )
                })?
                .into_iter()
                .map(Value::String)
                .collect();

            data.push(row);
        }

        let data_length = data.len();

        let request = ValueRange {
            major_dimension: None,
            range: None,
            values: Some(data),
        };

        let (_, _) = self
            .client
            .spreadsheets()
            .values_append(request, &self.id, &self.name)
            .value_input_option("USER_ENTERED")
            .add_scope("https://www.googleapis.com/auth/spreadsheets")
            .insert_data_option("INSERT_ROWS")
            .doit()
            .await
            .with_context(|| "Could not populate data")?;

        Ok(format!(
            "{} row(s) posted to sheet {}",
            data_length, self.name
        ))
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
            let (index_padding, _) =
                column_range_to_index(range).context("Could not parse the range")?;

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

fn filter_sheet_data(
    data: Vec<Map<String, Value>>,
    filters: HashMap<String, Vec<String>>,
) -> Vec<Map<String, Value>> {
    if filters.is_empty() {
        return data;
    }

    let filtered: Vec<Map<String, Value>> = data
        .into_iter()
        .filter(|row| {
            for (column, values) in &filters {
                let Some(cell_value) = row.get(column) else {
                    return false;
                };

                let matches = values.iter().any(|value| value == cell_value);

                if !matches {
                    return false;
                }
            }

            true
        })
        .collect();

    filtered
}

fn process_filter_data(raw_filters: Vec<String>) -> Result<HashMap<String, Vec<String>>> {
    let mut filters = HashMap::<String, Vec<String>>::new();

    for raw_filter in raw_filters {
        let (column, value) = match raw_filter.split_once("=") {
            Some(pair) => pair,
            None => return Err(anyhow!("Filters must look like A=value")),
        };

        let column = match valid_column(column) {
            Some(column) => column,
            None => return Err(anyhow!("'{}' is not a valid column", column)),
        };

        filters.entry(column).or_default().push(value.to_string());
    }

    Ok(filters)
}

fn valid_column(col: &str) -> Option<String> {
    let up = col.to_ascii_uppercase();
    if up.is_empty() || up.chars().all(|c| c.is_ascii_alphabetic()) {
        Some(up)
    } else {
        None
    }
}

fn guard_filters(args_range: &str, filters: &HashMap<String, Vec<String>>) -> Result<()> {
    let (min, max) = column_range_to_index(&format!("name!{}", args_range))
        .context("Could not parse the range")?;

    let mut filters_not_in_range: Vec<String> = vec![];
    for (name, _) in filters {
        let index = column_to_index(name.to_owned());

        if index < min || index > max {
            filters_not_in_range.push(name.to_owned());
        }
    }

    if !filters_not_in_range.is_empty() {
        return Err(anyhow!(
            "Filter column(s) [{}] are not inside range {}",
            filters_not_in_range.join(", "),
            args_range
        ));
    }

    Ok(())
}
