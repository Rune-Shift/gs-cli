use anyhow::{Context, Result};
use google_sheets4 as sheets4;
use google_sheets4::api::{
    AppendValuesResponse, BatchUpdateValuesRequest, BatchUpdateValuesResponse, ValueRange,
};
use hyper::client::HttpConnector;
use hyper_rustls::HttpsConnector;
use serde_json::Value;
use sheets4::Sheets;

#[allow(dead_code)]
pub async fn append(
    hub: &Sheets<HttpsConnector<HttpConnector>>,
    data: Vec<Value>,
    sheet_id: &str,
    range: &str,
) -> Result<AppendValuesResponse> {
    let request = ValueRange {
        major_dimension: None,
        range: None,
        values: Some(vec![data]),
    };

    let (_, response) = hub
        .spreadsheets()
        .values_append(request, sheet_id, range)
        .value_input_option("USER_ENTERED")
        .doit()
        .await
        .with_context(|| "Could not populate data")?;

    Ok(response)
}

#[allow(dead_code)]
pub async fn update(
    hub: &Sheets<HttpsConnector<HttpConnector>>,
    data: Vec<ValueRange>,
    sheet_id: &str,
) -> Result<BatchUpdateValuesResponse> {
    let batch_request = BatchUpdateValuesRequest {
        data: Some(data),
        include_values_in_response: None,
        response_date_time_render_option: None,
        response_value_render_option: None,
        value_input_option: Some("USER_ENTERED".to_string()),
    };

    let (_, response) = hub
        .spreadsheets()
        .values_batch_update(batch_request, sheet_id)
        .doit()
        .await
        .with_context(|| "Could not update data")?;

    Ok(response)
}
