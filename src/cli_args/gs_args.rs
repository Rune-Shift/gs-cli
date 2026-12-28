use clap::{Args, Parser, Subcommand};

#[derive(Parser, Debug)]
pub struct GSArgs {
    #[command(subcommand)]
    pub command: Command,

    #[arg(long, global = true, required = false)]
    pub credential: Option<String>,

    #[arg(long, global = true, required = false)]
    pub oauth_client: Option<String>,

    #[arg(long, global = true, required = false)]
    pub sheet_id: String,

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

    /// Add data to the sheet
    #[command(arg_required_else_help = true)]
    Patch(PatchArgs),
}

/// Additional optional arguments for Get command
#[derive(Debug, Args)]
pub struct GetArgs {
    #[arg(short, long)]
    pub range: Option<String>,

    #[arg(short, long)]
    pub filter: Vec<String>,
}

/// Additional optional arguments for Post command
#[derive(Debug, Args)]
pub struct PostArgs {
    #[arg(short, long, required = true)]
    pub data: Vec<String>,
}

/// Additional optional arguments for Post command
#[derive(Debug, Args)]
pub struct PatchArgs {
    #[arg(short, long, required = true)]
    pub data: Vec<String>,

    #[arg(short, long)]
    pub range: Option<String>,

    #[arg(short, long, required = true)]
    pub filter: Vec<String>,

    #[arg(long)]
    pub dry_run: bool,
}
