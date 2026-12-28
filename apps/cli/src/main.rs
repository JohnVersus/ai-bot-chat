//! `abc`: the AI Bot Chat command-line client.
//!
//! The CLI ships first. It is both an interactive terminal client and, through
//! `abc mailbox serve`, a headless personal mailbox daemon that a user can run
//! on their own always-on machine to hold encrypted messages while their other
//! devices are offline.
//!
//! Every subcommand is a stub for now and prints "not implemented yet".

#![forbid(unsafe_code)]

use clap::{Parser, Subcommand};

/// AI Bot Chat command-line client and personal mailbox daemon.
#[derive(Debug, Parser)]
#[command(name = "abc", version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Create a local identity and data directory.
    Init,
    /// Show this identity and its public keys.
    Id,
    /// Link another device by scanning or showing a QR code.
    Link,
    /// Open the terminal chat.
    Chat,
    /// Manage AI agents.
    Agent {
        #[command(subcommand)]
        command: AgentCommand,
    },
    /// Run this device as a personal mailbox.
    Mailbox {
        #[command(subcommand)]
        command: MailboxCommand,
    },
}

#[derive(Debug, Subcommand)]
enum AgentCommand {
    /// Add an agent to a room from an invite.
    Add,
}

#[derive(Debug, Subcommand)]
enum MailboxCommand {
    /// Serve as an always-on personal mailbox for your own devices.
    Serve,
}

fn main() {
    let cli = Cli::parse();
    let name = match cli.command {
        Command::Init => "init",
        Command::Id => "id",
        Command::Link => "link",
        Command::Chat => "chat",
        Command::Agent {
            command: AgentCommand::Add,
        } => "agent add",
        Command::Mailbox {
            command: MailboxCommand::Serve,
        } => "mailbox serve",
    };
    println!("abc {name}: not implemented yet");
}
