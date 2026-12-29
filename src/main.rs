mod cli_args;
mod print;
mod sheet;
mod sheet_model;
mod utils;

use crate::cli_args::gs_args::{Command, GSArgs};
use crate::print::fprint;
use crate::sheet::sheet::Sheet;
use anyhow::Result;
use clap::Parser;

#[tokio::main]
async fn main() {
    let args = GSArgs::parse();

    let credentials = args.credential.as_deref().unwrap_or("");
    let oauth_client = args.oauth_client.as_deref().unwrap_or("");

    if credentials.is_empty() && oauth_client.is_empty() {
        fprint(
            "Pass either service account credential or the oauth client information",
            2,
        );
    }

    let sheet_id = args.sheet_id.as_str();
    let sheet_name = args.sheet_name.as_str();

    if sheet_id.is_empty() {
        fprint("Sheet ID is missing", 2);
    }

    if sheet_name.is_empty() {
        fprint("Sheet name is missing", 2);
    }

    let sheet = match Sheet::with_service_account(sheet_id, sheet_name, credentials).await {
        Ok(val) => val,
        Err(error) => fprint(&error.to_string(), 1),
    };

    let command_result: Result<String> = match args.command {
        Command::Get(args) => sheet.get(args).await,
        Command::Post(args) => {
            for data in args.data {
                println!("{data}");
            }
            Ok(String::from(""))
        }
        Command::Patch(args) => {
            println!(
                "Filters: {:?}\nData: {:?}\nDry run:{}\nRange:{}",
                args.filter,
                args.data,
                args.dry_run,
                args.range.as_deref().unwrap_or("")
            );
            Ok(String::from(""))
        }
        Command::Delete(args) => {
            println!(
                "Filters: {:?}\nRange: {}\nDry run:{}",
                args.filter,
                args.range.as_deref().unwrap_or(""),
                args.dry_run,
            );
            Ok(String::from(""))
        }
    };

    match command_result {
        Ok(sheet) => fprint(&sheet, 0),
        Err(error) => fprint(&error.to_string(), 1),
    };
}
