use std::ffi::OsString;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(name = "fabric", about = "Deterministic project architecture compiler")]
pub(crate) struct Cli {
    #[arg(long, value_enum, default_value_t, global = true)]
    pub(crate) format: OutputFormat,

    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
pub(crate) enum OutputFormat {
    #[default]
    Human,
    Json,
}

impl OutputFormat {
    pub(crate) fn from_raw_args(args: &[OsString]) -> Self {
        args.windows(2)
            .find_map(|pair| {
                (pair[0] == "--format")
                    .then(|| pair[1].to_str())
                    .flatten()
                    .and_then(|value| match value {
                        "json" => Some(Self::Json),
                        "human" => Some(Self::Human),
                        _ => None,
                    })
            })
            .unwrap_or_default()
    }
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    Init {
        #[arg(long, default_value = "rust-http-sqlite")]
        profile: String,
    },
    Validate,
    Plan {
        #[arg(long)]
        update_lock: bool,
    },
    Generate {
        #[arg(long)]
        update_lock: bool,
    },
    Check,
    Explain {
        query: String,
    },
}

