use std::{any::type_name_of_val, collections::HashMap, env::var, fs::create_dir_all, path::Path};

use anyhow::{anyhow, Context, Ok, Result};
use google_sheets4::{
    self as sheets4,
    api::{
        BatchUpdateSpreadsheetRequest, BatchUpdateValuesRequest, DeleteDimensionRequest,
        DimensionRange, Request, ValueRange,
    },
    oauth2::{read_application_secret, InstalledFlowAuthenticator, InstalledFlowReturnMethod},
};

use hyper::client::HttpConnector;
use hyper::Client;
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use indexmap::IndexMap;
use serde_json::{Map, Value};
use sheets4::{oauth2, oauth2::ServiceAccountAuthenticator, Sheets};

use crate::{
    cli_args::gs_args::{DeleteArgs, GetArgs, PatchArgs, PostArgs},
    delegates::browser_delegate::BrowserDelegate,
    models::sheet_model::SheetModel,
    utils::column_util::{
        column_range_to_index, column_to_index, get_start_padding, index_to_column_name,
    },
};

type SheetData = IndexMap<String, Map<String, Value>>;

pub struct Sheet {
    pub id: String,
    pub name: String,
    pub client: Sheets<HttpsConnector<HttpConnector>>,
}

impl Sheet {
    pub async fn with_oauth_client(id: &str, name: &str, path: &str) -> Result<Sheet> {
        let app_secret = read_application_secret(path)
            .await
            .with_context(|| "Not an OAuth client file")?;


        let home_dir = var("HOME").with_context(|| "Could not resolve home directory")?;
        let token_dir = Path::new(&home_dir).join(".config").join("gs");

        create_dir_all(&token_dir).with_context(|| "Could not create the token directory")?;

        let authorization = InstalledFlowAuthenticator::builder(
            app_secret,
            InstalledFlowReturnMethod::HTTPRedirect,
        )
        .flow_delegate(Box::new(BrowserDelegate))
        .persist_tokens_to_disk(token_dir.join("oauth_token.json"))
        .build()
        .await
        .with_context(|| "Could not build the OAuth2 connection")?;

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

    pub async fn with_service_account(id: &str, name: &str, path: &str) -> Result<Sheet> {
        let credentials = oauth2::read_service_account_key(path)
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
        let range = resolve_range(args.range);
        let filters = process_filter_data(&args.filter)?;

        guard_filters(&range, &filters)?;

        let sheet_model = fetch_data(self, &range, &filters).await?;

        let serialized_sheet_model = serde_json::to_string(&sheet_model)
            .with_context(|| "Could not serialize sheet data")?;

        Ok(serialized_sheet_model)
    }

    pub async fn post(self: &Self, args: PostArgs) -> Result<String> {
        let data = process_post_args_data(args.data)?;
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

    pub async fn patch(self: &Self, args: PatchArgs) -> Result<String> {
        let range = resolve_range(args.range);
        let filters = process_filter_data(&args.filter)?;

        guard_filters(&range, &filters)?;

        let data = process_patch_args_data(args.data)?;

        let sheet_model = fetch_data(self, &range, &filters).await?;

        match sheet_model.values.len() {
            0 => Err(anyhow!(
                "No match found for filter {}",
                &args.filter.join(" ")
            )),
            1 => {
                if args.dry_run {
                    let mut output = IndexMap::<String, Map<String, Value>>::new();

                    let current_values = sheet_model
                        .values
                        .values()
                        .next()
                        .with_context(|| anyhow!("Could not extract current values"))?
                        .clone();

                    let mut updated_values = current_values.clone();

                    for (column, value) in &data {
                        updated_values.insert(column.clone(), Value::String(value.clone()));
                    }

                    output.insert(String::from("current"), current_values);
                    output.insert(String::from("updated"), updated_values);

                    return serde_json::to_string(&output)
                        .with_context(|| "Could not serialize sheet data");
                } else {
                    let position = sheet_model
                        .values
                        .keys()
                        .next()
                        .with_context(|| "Could not resolve the row position")?;

                    let ranges: Vec<ValueRange> = data
                        .iter()
                        .map(|(column, value)| ValueRange {
                            major_dimension: None,
                            range: Some(format!("{}!{}{}", self.name, column, position)),
                            values: Some(vec![vec![Value::String(value.to_owned())]]),
                        })
                        .collect();
                    let batch_request = BatchUpdateValuesRequest {
                        data: Some(ranges),
                        include_values_in_response: None,
                        response_date_time_render_option: None,
                        response_value_render_option: None,
                        value_input_option: Some("USER_ENTERED".to_string()),
                    };

                    let (_, _) = self
                        .client
                        .spreadsheets()
                        .values_batch_update(batch_request, &self.id)
                        .add_scope("https://www.googleapis.com/auth/spreadsheets")
                        .doit()
                        .await
                        .with_context(|| "Could not update row")?;

                    let updated_columns: Vec<String> =
                        data.into_iter().map(|(column, _)| column).collect();
                    Ok(format!(
                        "Column(s) [{}] at row {} have been updated",
                        updated_columns.join(", "),
                        position
                    ))
                }
            }
            n => Err(anyhow!(
                "Matched {} rows. Nothing written; narrow the selector with --filter or --range",
                n
            )),
        }
    }

    pub async fn delete(self: &Self, args: DeleteArgs) -> Result<String> {
        let range = resolve_range(args.range);
        let filters = process_filter_data(&args.filter)?;

        guard_filters(&range, &filters)?;

        let data = fetch_data(self, &range, &filters).await?.values;

        if data.is_empty() {
            return Ok(String::from("Nothing to delete"));
        }

        if args.dry_run {
            let serialized =
                serde_json::to_string(&data).with_context(|| "Could not serialize sheet data")?;

            return Ok(format!("{} row(s) to delete:\n{}", data.len(), serialized));
        } else {
            let mut rows: Vec<i32> = data
                .keys()
                .map(|key| {
                    key.clone().parse().with_context(|| {
                        format!("Expected number, got {}:{}", type_name_of_val(&key), key)
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            rows.sort_unstable_by(|a, b| b.cmp(a));

            let (_, spreadsheet) = self
                .client
                .spreadsheets()
                .get(&self.id)
                .add_scope("https://www.googleapis.com/auth/spreadsheets")
                .doit()
                .await
                .with_context(|| "Could not fetch spreadsheet metadata")?;

            let sheet_id = spreadsheet
                .sheets
                .unwrap_or_default()
                .into_iter()
                .find_map(|sheet| {
                    let props = sheet.properties?;
                    if props.title.as_deref() == Some(self.name.as_str()) {
                        props.sheet_id
                    } else {
                        None
                    }
                })
                .with_context(|| format!("Sheet {} was not found in the spreadsheet", self.name))?;

            let requests: Vec<Request> = rows
                .iter()
                .map(|row| Request {
                    delete_dimension: Some(DeleteDimensionRequest {
                        range: Some(DimensionRange {
                            dimension: Some("ROWS".to_string()),
                            sheet_id: Some(sheet_id),
                            start_index: Some(row - 1),
                            end_index: Some(*row),
                        }),
                    }),
                    ..Default::default()
                })
                .collect::<Vec<_>>();

            self.client
                .spreadsheets()
                .batch_update(
                    BatchUpdateSpreadsheetRequest {
                        requests: Some(requests),
                        ..Default::default()
                    },
                    &self.id,
                )
                .add_scope("https://www.googleapis.com/auth/spreadsheets")
                .doit()
                .await
                .with_context(|| "Could not delete row(s)")?;

            rows.sort_unstable_by(|a, b| a.cmp(b));
            Ok(format!(
                "{} row(s) [{}] deleted",
                rows.len(),
                rows.iter()
                    .map(i32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        }
    }
}

/// Transforms the api returned data
///
/// into a more manageable, readable data structure
fn process_sheet_data(range: &str, raw_values: Option<Vec<Vec<Value>>>) -> Result<SheetData> {
    let mut values: IndexMap<String, Map<String, Value>> = IndexMap::new();

    match raw_values {
        None => { /*no-op*/ }
        Some(raw_values) => {
            let max_length = raw_values.iter().map(|row| row.len()).max().unwrap_or(0);
            let (column_padding, _) =
                column_range_to_index(range).context("Could not parse the range")?;

            let row_padding = get_start_padding(range).unwrap_or(1);

            for (index, rows) in raw_values.iter().enumerate() {
                let mut map = Map::<String, Value>::new();
                let absolute_position = (index as u32) + row_padding;
                for i in 0..max_length {
                    let cell_value = rows.get(i).and_then(|v| v.as_str()).unwrap_or("");
                    let column_name = index_to_column_name((i as u32) + column_padding);
                    map.insert(column_name, Value::String(cell_value.to_string()));
                }

                values.insert(String::from(absolute_position.to_string()), map);
            }
        }
    }

    Ok(values)
}

/// Applies [filters] to [SheetData]
///
/// Triggered by passing --filter args
fn filter_data(data: SheetData, filters: &HashMap<String, Vec<String>>) -> SheetData {
    let filtered: SheetData = data
        .into_iter()
        .filter(|(_, row)| {
            for (column, values) in filters {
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

/// Processes the filters passed through args
fn process_filter_data(raw_filters: &Vec<String>) -> Result<HashMap<String, Vec<String>>> {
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

/// Checks if the passed column name is a valid name
fn valid_column(col: &str) -> Option<String> {
    let up = col.to_ascii_uppercase();
    if up.is_empty() {
        return None;
    }

    if up.chars().all(|c| c.is_ascii_alphabetic()) {
        Some(up)
    } else {
        None
    }
}

/// Checks whether the filters passed through args
/// are in range of the resolved range.
///
/// If not, error is returned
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

/// Returns either the range passed through args
/// or a default one [A:ZZZ]
fn resolve_range(range: Option<String>) -> String {
    return range.as_deref().unwrap_or("A:ZZZ").to_string();
}

/// Process data passed through --data flags
///
/// Used by [post]
fn process_post_args_data(args_data: Vec<String>) -> Result<Vec<Vec<Value>>> {
    let mut data: Vec<Vec<Value>> = Vec::new();

    for arg_data in args_data {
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

    Ok(data)
}

/// Process data passed through --data flags
///
/// Used by [patch]
fn process_patch_args_data(args_data: Vec<String>) -> Result<Vec<(String, String)>> {
    let mut values: Vec<(String, String)> = vec![];

    for args_data in args_data {
        let (column, value) = args_data
            .split_once("=")
            .ok_or_else(|| anyhow!("Data must be in the format A=value, got {}", args_data))?;

        let column =
            valid_column(column).ok_or_else(|| anyhow!("{} is not a valid column", column))?;

        if values.iter().any(|existing| existing.0 == column) {
            return Err(anyhow!("Duplicate column '{}' in --data", column));
        }

        values.push((column, String::from(value)));
    }

    Ok(values)
}

/// Fetch data from google sheet
///
/// Will apply the filters if not empty
async fn fetch_data(
    sheet: &Sheet,
    range: &str,
    filters: &HashMap<String, Vec<String>>,
) -> Result<SheetModel> {
    let (_, response) = sheet
        .client
        .spreadsheets()
        .values_get(&sheet.id, &format!("{}!{}", sheet.name, range))
        .add_scope("https://www.googleapis.com/auth/spreadsheets")
        .doit()
        .await
        .with_context(|| "Could not fetch data")?;

    let response_range = response.range.unwrap_or_else(String::new);
    let data = process_sheet_data(&response_range, response.values)?;

    Ok(SheetModel {
        values: filter_data(data, filters),
        range: response_range,
    })
}
