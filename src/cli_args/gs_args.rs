use clap::{Args, Parser, Subcommand};

#[derive(Parser, Debug)]
pub struct GSArgs {
    #[command(subcommand)]
    pub command: Command,

    /// path to a service-account JSON key
    #[arg(long, global = true)]
    pub service_account: Option<String>,

    /// path to an OAuth client config (Google's download, as-is)
    #[arg(long, global = true)]
    pub oauth_client: Option<String>,

    /// Spreadsheet ID
    #[arg(long, global = true, required = false)]
    pub sheet_id: String,

    /// Spreadsheet tab name
    #[arg(long, global = true, required = false)]
    pub sheet_name: String,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Get prettified sheet data
    Get(GetArgs),

    /// Add data to the sheet
    #[command(arg_required_else_help = true)]
    Post(PostArgs),

    /// Update data in the sheet
    #[command(arg_required_else_help = true)]
    Patch(PatchArgs),

    /// Remove data from the sheet
    #[command(arg_required_else_help = true)]
    Delete(DeleteArgs),
}

/// Arguments for Get command
#[derive(Debug, Args)]
pub struct GetArgs {
    /// part of the sheet to read: I:J, A1:D10, A5:A
    #[arg(short, long)]
    pub range: Option<String>,

    /// rows to select, COL=VALUE; repeatable (same column = OR)
    #[arg(short, long)]
    pub filter: Vec<String>,
}

/// Arguments for Post command
#[derive(Debug, Args)]
pub struct PostArgs {
    /// one row as a JSON array of strings; repeatable for more rows
    #[arg(short, long, required = true)]
    pub data: Vec<String>,
}

/// Arguments for Patch command
#[derive(Debug, Args)]
pub struct PatchArgs {
    /// column to update, COL=VALUE; repeatable
    #[arg(short, long, required = true)]
    pub data: Vec<String>,

    /// part of the sheet to search: I:J, A1:D10, A5:A
    #[arg(short, long)]
    pub range: Option<String>,

    /// the row to update, COL=VALUE; must match exactly one
    #[arg(short, long, required = true)]
    pub filter: Vec<String>,

    /// preview the change, write nothing
    #[arg(long)]
    pub dry_run: bool,
}

/// Arguments for Delete command
#[derive(Debug, Args)]
pub struct DeleteArgs {
    /// part of the sheet to search: I:J, A1:D10, A5:A
    #[arg(short, long)]
    pub range: Option<String>,

    /// rows to delete, COL=VALUE; repeatable
    #[arg(short, long, required = true)]
    pub filter: Vec<String>,

    /// show the rows, delete nothing
    #[arg(long)]
    pub dry_run: bool,
}
