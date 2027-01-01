mod cli_args;
mod delegates;
mod models;
mod print;
mod sheet;
mod utils;

use crate::cli_args::gs_args::{Command, GSArgs};
use crate::print::fprint;
use crate::sheet::sheet::Sheet;
use anyhow::Result;
use clap::Parser;

#[tokio::main]
async fn main() {
    let args = GSArgs::parse();

    let service_account = args.service_account.as_deref().unwrap_or("");
    let oauth_client = args.oauth_client.as_deref().unwrap_or("");

    if service_account.is_empty() && oauth_client.is_empty() {
        fprint("Pass either --service-account or --oauth-client", 2);
    }

    if !service_account.is_empty() && !oauth_client.is_empty() {
        fprint("Only 1 auth flow is supported at a time", 2);
    }

    let sheet_id = args.sheet_id.as_str();
    let sheet_name = args.sheet_name.as_str();

    if sheet_id.is_empty() {
        fprint("Sheet ID is missing", 2);
    }

    if sheet_name.is_empty() {
        fprint("Sheet name is missing", 2);
    }

    let sheet = if service_account.is_empty() {
        Sheet::with_oauth_client(sheet_id, sheet_name, oauth_client).await
    } else {
        Sheet::with_service_account(sheet_id, sheet_name, service_account).await
    };

    let sheet = match sheet {
        Ok(val) => val,
        Err(error) => fprint(&format!("{error:#}"), 1),
    };

    let command_result: Result<String> = match args.command {
        Command::Get(args) => sheet.get(args).await,
        Command::Post(args) => sheet.post(args).await,
        Command::Patch(args) => sheet.patch(args).await,
        Command::Delete(args) => sheet.delete(args).await,
    };

    match command_result {
        Ok(sheet) => fprint(&sheet, 0),
        Err(error) => fprint(&format!("{error:#}"), 1),
    };
}
