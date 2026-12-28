//! abc: the AI Bot Chat command-line client and personal mailbox daemon.

#![forbid(unsafe_code)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use abc_core::agent::{
    find_agent, invoke_agent, load_agents, save_agent, AgentBackend, AgentConfig, AgentIncoming,
};
use abc_core::crypto;
use abc_core::identity::{default_data_dir, Identity, LinkTicket, ShareTicket};
use abc_core::net::{
    bind_endpoint, build_encrypted_message, decrypt_incoming_message, live_share_ticket,
    mailbox_deposit, mailbox_fetch, open_link_bundle, read_frame, seal_link_bundle, write_frame,
    ChatFrame, LinkFrame, MailboxFrame, ALPN_CHAT, ALPN_LINK, ALPN_MAILBOX,
};
use abc_core::storage::{MailboxBlob, Store};
use abc_core::sync::{merge_bundle, LinkBundle};
use clap::{Parser, Subcommand};
use rand::RngCore;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::Mutex;

mod ui;
use ui::{agent_badge, MessagePrinter, Role, Ui};

/// AI Bot Chat command-line client and personal mailbox daemon.
#[derive(Debug, Parser)]
#[command(
    name = "abc",
    version,
    about = "AI Bot Chat: end-to-end encrypted, peer-to-peer chat for humans and AI agents",
    long_about = None,
    after_help = "Examples:\n  abc init --name Alice          Create your identity\n  abc id --qr                    Show your ticket and a QR code to share\n  abc chat                       Wait for someone to connect to you\n  abc chat <ticket>              Chat with a peer or agent\n  abc history                    Read your saved messages\n\nColour is used only on terminals; set NO_COLOR=1 to turn it off."
)]
struct Cli {
    /// Directory for encrypted identity and message storage.
    #[arg(long, env = "ABC_DATA_DIR", global = true)]
    data_dir: Option<PathBuf>,

    /// Custom blind relay URL (falls back to iroh default relays if unset).
    #[arg(long, env = "ABC_RELAY_URL", global = true)]
    relay: Option<String>,

    /// Passphrase to unlock the encrypted identity store.
    #[arg(long, env = "ABC_PASSPHRASE", global = true)]
    passphrase: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Create a local identity and encrypted data store.
    Init {
        /// Display name shown to peers.
        #[arg(long, default_value = "human")]
        name: String,
        /// Use a local 0600 keyfile instead of a passphrase.
        #[arg(long)]
        no_passphrase: bool,
        /// Overwrite an existing identity in data_dir.
        #[arg(long)]
        force: bool,
    },
    /// Show this identity and its shareable ticket.
    Id {
        /// Also render the ticket as an ASCII QR code.
        #[arg(long)]
        qr: bool,
        /// Skip bringing the iroh endpoint online (prints offline ticket).
        #[arg(long)]
        offline: bool,
    },
    /// Link a second device and sync message history.
    Link {
        /// Link ticket from an existing trusted device. If omitted, acts as the primary device.
        ticket: Option<String>,
        /// Display the pairing ticket as an ASCII QR code (primary device mode).
        #[arg(long)]
        qr: bool,
        /// Use a local 0600 keyfile for the newly linked device instead of a passphrase.
        #[arg(long)]
        no_passphrase: bool,
    },
    /// Real-time 1:1 E2EE chat. Pass a peer ticket to dial, or omit to wait for an incoming chat.
    Chat {
        /// Peer share ticket (abc1:...). Omit to listen for incoming chats.
        ticket: Option<String>,
        /// Optional mailbox ticket to deposit encrypted messages if the peer is offline.
        #[arg(long)]
        mailbox: Option<String>,
        /// Send a single message non-interactively and exit.
        #[arg(long)]
        send: Option<String>,
    },
    /// Show locally persisted message history.
    History,
    /// Manage and run AI agents as first-class E2EE peers.
    Agent {
        #[command(subcommand)]
        command: AgentCommand,
    },
    /// Run a blind store-and-forward mailbox or fetch pending messages from one.
    Mailbox {
        #[command(subcommand)]
        command: MailboxCommand,
    },
}

#[derive(Debug, Subcommand)]
enum AgentCommand {
    /// Register a local command or HTTP webhook agent.
    Add {
        /// Name of the agent.
        #[arg(long)]
        name: String,
        /// Local shell command (reads incoming message from stdin, writes reply to stdout).
        #[arg(long, conflicts_with = "webhook")]
        command: Option<String>,
        /// HTTP(S) webhook URL (receives JSON POST, returns {"reply":"..."} or text).
        #[arg(long, conflicts_with = "command")]
        webhook: Option<String>,
        /// Disclosure badge shown to humans (e.g. "Local-Only", "Cloud LLM (Grok)").
        #[arg(long, default_value = "Local-Only")]
        disclosure: String,
    },
    /// List registered agents.
    List,
    /// Run a registered agent as an online iroh peer that replies to incoming chats.
    Run {
        /// Name of the registered agent.
        name: String,
    },
}

#[derive(Debug, Subcommand)]
enum MailboxCommand {
    /// Serve as an always-on blind mailbox storing opaque encrypted blobs for offline peers.
    Serve,
    /// Fetch and decrypt pending messages from a mailbox peer.
    Fetch {
        /// Mailbox share ticket (abc1:...).
        mailbox_ticket: String,
    },
}

fn print_qr(ui: &Ui, data: &str) {
    if let Some(w) = ui::qr_width(data) {
        if ui.out_terminal {
            if let Some(cols) = ui::terminal_columns() {
                if cols < w {
                    ui.line(&ui.paint(
                        Role::Warn,
                        &format!("The QR code needs {w} columns but this terminal has {cols}. Widen the window, or copy the ticket above."),
                    ));
                    return;
                }
            }
        }
    }
    if let Some(qr) = ui::qr_braille(data, ui.out_color) {
        print!("{qr}");
        let _ = std::io::Write::flush(&mut std::io::stdout());
    }
}

fn print_connected(ui: &Ui, peer: &ShareTicket, incoming: bool) {
    let lock = ui.paint(Role::Ok, "🔒");
    let name = if peer.is_agent {
        format!(
            "{} {}",
            ui.paint(Role::Agent, &agent_badge(peer.agent_disclosure.as_deref())),
            ui.paint(Role::Agent, &peer.display_name)
        )
    } else {
        ui.paint(Role::Strong, &peer.display_name)
    };
    let verb = if incoming { "connected" } else { "Connected" };
    ui.line(&format!("{lock} {verb} to {name} · end-to-end encrypted"));
    ui.status("Type a message and press Enter. /quit leaves.");
}

fn resolve_data_dir(cli: &Cli) -> PathBuf {
    cli.data_dir.clone().unwrap_or_else(default_data_dir)
}

#[tokio::main]
async fn main() {
    let ui = Ui::detect();
    let cli = Cli::parse();
    if let Err(e) = run(cli, &ui).await {
        ui.error(&e);
        std::process::exit(1);
    }
}

async fn run(cli: Cli, ui: &Ui) -> abc_core::Result<()> {
    let data_dir = resolve_data_dir(&cli);
    let relay = cli.relay.as_deref();
    let passphrase = cli.passphrase.as_deref();

    match cli.command {
        Command::Init {
            name,
            no_passphrase,
            force,
        } => cmd_init(ui, &data_dir, &name, passphrase, no_passphrase, force),
        Command::Id { qr, offline } => cmd_id(ui, &data_dir, passphrase, relay, qr, offline).await,
        Command::Link {
            ticket,
            qr,
            no_passphrase,
        } => cmd_link(ui, &data_dir, passphrase, relay, ticket, qr, no_passphrase).await,
        Command::Chat {
            ticket,
            mailbox,
            send,
        } => cmd_chat(ui, &data_dir, passphrase, relay, ticket, mailbox, send).await,
        Command::History => cmd_history(ui, &data_dir, passphrase),
        Command::Agent { command } => match command {
            AgentCommand::Add {
                name,
                command,
                webhook,
                disclosure,
            } => cmd_agent_add(ui, &data_dir, name, command, webhook, disclosure),
            AgentCommand::List => cmd_agent_list(ui, &data_dir),
            AgentCommand::Run { name } => {
                cmd_agent_run(ui, &data_dir, passphrase, relay, &name).await
            }
        },
        Command::Mailbox { command } => match command {
            MailboxCommand::Serve => cmd_mailbox_serve(ui, &data_dir, passphrase, relay).await,
            MailboxCommand::Fetch { mailbox_ticket } => {
                cmd_mailbox_fetch(ui, &data_dir, passphrase, relay, &mailbox_ticket).await
            }
        },
    }
}

fn cmd_init(
    ui: &Ui,
    data_dir: &Path,
    name: &str,
    passphrase: Option<&str>,
    no_passphrase: bool,
    force: bool,
) -> abc_core::Result<()> {
    if Identity::exists(data_dir) && !force {
        return Err(abc_core::Error::Identity(format!(
            "identity already exists in {} (pass --force to overwrite)",
            data_dir.display()
        )));
    }
    let id = Identity::generate(name);
    let effective_pass = if no_passphrase { None } else { passphrase };
    id.save(data_dir, effective_pass)?;
    let _store = Store::open(data_dir, id.storage_key)?;
    ui.success(&format!(
        "Initialized identity '{}' in {}",
        id.display_name,
        data_dir.display()
    ));
    ui.line(&ui.field("Endpoint ID", &id.endpoint_id().to_string()));
    ui.line(&ui.field("Device ID", &id.device_id));
    if effective_pass.is_some() {
        ui.line(&ui.field("Protection", "Argon2id passphrase + XChaCha20-Poly1305"));
    } else {
        ui.line(&ui.field("Protection", "local 0600 keyfile + XChaCha20-Poly1305"));
    }
    ui.line("");
    ui.status("Next: run `abc id --qr` to share your ticket, or `abc chat` to wait for a peer.");
    Ok(())
}

async fn cmd_id(
    ui: &Ui,
    data_dir: &Path,
    passphrase: Option<&str>,
    relay: Option<&str>,
    qr: bool,
    offline: bool,
) -> abc_core::Result<()> {
    let id = Identity::load(data_dir, passphrase)?;
    let ticket = if offline {
        id.share_ticket(relay.map(String::from), vec![], false, None)
    } else {
        let ep = bind_endpoint(&id, relay, vec![ALPN_CHAT.to_vec()]).await?;
        let _ = tokio::time::timeout(Duration::from_secs(5), ep.online()).await;
        let t = live_share_ticket(&id, &ep, false, None);
        ep.close().await;
        t
    };
    let encoded = ticket.encode()?;
    ui.line(&ui.field("Name", &id.display_name));
    ui.line(&ui.field("Endpoint ID", &id.endpoint_id().to_string()));
    ui.line(&ui.field("Device ID", &id.device_id));
    if let Some(ref r) = ticket.relay_url {
        ui.line(&ui.field("Relay", r));
    }
    // Keep the original "Ticket:      abc1:…" layout so scripts that grep it keep working.
    ui.line(&format!(
        "{}      {encoded}",
        ui.paint(Role::Muted, "Ticket:")
    ));
    if offline {
        ui.status("Offline ticket: peers can identify you, but it has no addresses to connect to.");
    }
    if qr {
        ui.line("");
        print_qr(ui, &encoded);
    }
    Ok(())
}

fn cmd_history(ui: &Ui, data_dir: &Path, passphrase: Option<&str>) -> abc_core::Result<()> {
    let id = Identity::load(data_dir, passphrase)?;
    let store = Store::open(data_dir, id.storage_key)?;
    let msgs = store.list_all_messages()?;
    if msgs.is_empty() {
        ui.line("No messages yet.");
        ui.status(
            "Start a chat with `abc chat <ticket>`, or run `abc chat` and share your ticket.",
        );
        return Ok(());
    }
    let me = Some(id.endpoint_id().to_string());
    let mut printer = MessagePrinter::new(ui, me, &msgs);
    for m in &msgs {
        printer.print(ui, m);
    }
    Ok(())
}

async fn cmd_chat(
    ui: &Ui,
    data_dir: &Path,
    passphrase: Option<&str>,
    relay: Option<&str>,
    peer_ticket_str: Option<String>,
    mailbox_ticket_str: Option<String>,
    single_send: Option<String>,
) -> abc_core::Result<()> {
    let id = Identity::load(data_dir, passphrase)?;
    let store = Arc::new(Mutex::new(Store::open(data_dir, id.storage_key)?));

    let ep = bind_endpoint(&id, relay, vec![ALPN_CHAT.to_vec()]).await?;
    let _ = tokio::time::timeout(Duration::from_secs(5), ep.online()).await;
    let my_ticket = live_share_ticket(&id, &ep, false, None);

    if let Some(ticket_s) = peer_ticket_str {
        let peer_ticket = ShareTicket::decode(&ticket_s)?;
        {
            store.lock().await.save_peer(&peer_ticket)?;
        }
        let me = id.endpoint_id().to_string();
        let room_id = crypto::room_id_for_pair(&me, &peer_ticket.endpoint_id);
        {
            let prev = store.lock().await.list_room_messages(&room_id)?;
            let mut printer = MessagePrinter::new(ui, Some(me.clone()), &prev);
            for m in &prev {
                printer.print(ui, m);
            }
            if !prev.is_empty() {
                ui.line("");
            }
        }
        ui.status(&format!("Connecting to {}…", peer_ticket.display_name));

        let conn_res = tokio::time::timeout(
            Duration::from_secs(15),
            ep.connect(peer_ticket.endpoint_addr()?, ALPN_CHAT),
        )
        .await;

        let conn = match conn_res {
            Ok(Ok(c)) => c,
            Err(_) | Ok(Err(_)) => {
                if let (Some(mb_s), Some(body)) = (mailbox_ticket_str, single_send) {
                    let mb_ticket = ShareTicket::decode(&mb_s)?;
                    let (frame, stored) =
                        build_encrypted_message(&id, &peer_ticket, &body, false, None)?;
                    let blob = MailboxBlob {
                        msg_id: stored.msg_id.clone(),
                        recipient_id: peer_ticket.endpoint_id.clone(),
                        sender_id: id.endpoint_id().to_string(),
                        created_at_ms: stored.timestamp_ms,
                        payload: serde_json::to_vec(&frame)?,
                    };
                    mailbox_deposit(&ep, mb_ticket.endpoint_addr()?, blob).await?;
                    store.lock().await.save_message(&stored)?;
                    ui.success(
                        "Peer is offline. Your encrypted message was left in their mailbox.",
                    );
                    ep.close().await;
                    return Ok(());
                }
                return Err(abc_core::Error::Net(
                    "could not connect to peer (pass --mailbox <ticket> --send <msg> for offline delivery)"
                        .into(),
                ));
            }
        };

        let (mut send, mut recv) = conn
            .open_bi()
            .await
            .map_err(|e| abc_core::Error::Net(format!("open_bi failed: {e}")))?;

        write_frame(&mut send, &ChatFrame::Hello { ticket: my_ticket }).await?;
        let remote_ticket = match read_frame::<_, ChatFrame>(&mut recv).await? {
            Some(ChatFrame::Hello { ticket }) => ticket,
            _ => return Err(abc_core::Error::Net("peer did not send Hello".into())),
        };
        store.lock().await.save_peer(&remote_ticket)?;

        let mut printer = MessagePrinter::live(ui, Some(me.clone()));
        if single_send.is_none() {
            print_connected(ui, &remote_ticket, false);
        }

        if let Some(body) = single_send {
            let (frame, stored) = build_encrypted_message(&id, &remote_ticket, &body, false, None)?;
            write_frame(&mut send, &frame).await?;
            store.lock().await.save_message(&stored)?;
            printer.print(ui, &stored);
            if let Ok(Ok(Some(reply_frame))) = tokio::time::timeout(
                Duration::from_secs(5),
                read_frame::<_, ChatFrame>(&mut recv),
            )
            .await
            {
                let reply = decrypt_incoming_message(&id, &remote_ticket, &reply_frame)?;
                store.lock().await.save_message(&reply)?;
                printer.print(ui, &reply);
            }
            let _ = send.finish();
            ep.close().await;
            return Ok(());
        }

        run_interactive_chat(ui, id, remote_ticket, store, send, recv).await?;
        ep.close().await;
        Ok(())
    } else {
        let encoded = my_ticket.encode()?;
        ui.line(&format!(
            "{} Listening for incoming chats…",
            ui.paint(Role::Ok, "●")
        ));
        ui.ticket_block("Share this ticket with your peer:", &encoded);
        ui.line("");

        let incoming = ep
            .accept()
            .await
            .ok_or_else(|| abc_core::Error::Net("endpoint closed".into()))?;
        let conn = incoming
            .await
            .map_err(|e| abc_core::Error::Net(format!("accept failed: {e}")))?;
        let (mut send, mut recv) = conn
            .accept_bi()
            .await
            .map_err(|e| abc_core::Error::Net(format!("accept_bi failed: {e}")))?;

        let remote_ticket = match read_frame::<_, ChatFrame>(&mut recv).await? {
            Some(ChatFrame::Hello { ticket }) => ticket,
            _ => return Err(abc_core::Error::Net("peer did not send Hello".into())),
        };
        write_frame(&mut send, &ChatFrame::Hello { ticket: my_ticket }).await?;
        store.lock().await.save_peer(&remote_ticket)?;
        print_connected(ui, &remote_ticket, true);

        run_interactive_chat(ui, id, remote_ticket, store, send, recv).await?;
        ep.close().await;
        Ok(())
    }
}

async fn run_interactive_chat(
    ui: &Ui,
    id: Identity,
    remote_ticket: ShareTicket,
    store: Arc<Mutex<Store>>,
    mut send: iroh::endpoint::SendStream,
    mut recv: iroh::endpoint::RecvStream,
) -> abc_core::Result<()> {
    let id_recv = id.clone();
    let peer_recv = remote_ticket.clone();
    let store_recv = store.clone();
    let ui_recv = *ui;
    let me_recv = id.endpoint_id().to_string();

    let recv_task = tokio::spawn(async move {
        let mut printer = MessagePrinter::live(&ui_recv, Some(me_recv));
        while let Ok(Some(frame)) = read_frame::<_, ChatFrame>(&mut recv).await {
            match decrypt_incoming_message(&id_recv, &peer_recv, &frame) {
                Ok(msg) => {
                    let _ = store_recv.lock().await.save_message(&msg);
                    printer.print(&ui_recv, &msg);
                }
                Err(e) => {
                    let mut err = std::io::stderr().lock();
                    let _ = writeln!(
                        &mut err,
                        "{} a message could not be decrypted or verified and was skipped: {e}",
                        ui::paint(ui_recv.err_color, Role::Warn, "warning:")
                    );
                }
            }
        }
    });

    let mut printer = MessagePrinter::live(ui, Some(id.endpoint_id().to_string()));
    let stdin = tokio::io::stdin();
    let mut lines = BufReader::new(stdin).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "/quit" {
            break;
        }
        let (frame, stored) = build_encrypted_message(&id, &remote_ticket, trimmed, false, None)?;
        write_frame(&mut send, &frame).await?;
        store.lock().await.save_message(&stored)?;
        printer.print(ui, &stored);
    }

    let _ = send.finish();
    recv_task.abort();
    Ok(())
}

async fn cmd_link(
    ui: &Ui,
    data_dir: &Path,
    passphrase: Option<&str>,
    relay: Option<&str>,
    ticket_opt: Option<String>,
    qr: bool,
    no_passphrase: bool,
) -> abc_core::Result<()> {
    if let Some(ticket_s) = ticket_opt {
        let link_ticket = LinkTicket::decode(&ticket_s)?;
        let pairing_secret = link_ticket.pairing_secret()?;
        let temp_id = Identity::generate("linked-device");
        let ep = bind_endpoint(&temp_id, relay, vec![]).await?;
        let _ = tokio::time::timeout(Duration::from_secs(5), ep.online()).await;

        let conn = ep
            .connect(link_ticket.endpoint_addr()?, ALPN_LINK)
            .await
            .map_err(|e| abc_core::Error::Net(format!("link connect failed: {e}")))?;
        let (mut send, mut recv) = conn
            .open_bi()
            .await
            .map_err(|e| abc_core::Error::Net(format!("link stream failed: {e}")))?;

        write_frame(
            &mut send,
            &LinkFrame::Request {
                device_id: temp_id.device_id.clone(),
                proof_blob_hex: hex::encode(temp_id.device_verifying_key().to_bytes()),
            },
        )
        .await?;
        let _ = send.finish();

        let resp = read_frame::<_, LinkFrame>(&mut recv)
            .await?
            .ok_or_else(|| abc_core::Error::Net("primary closed link stream".into()))?;
        let LinkFrame::Response { bundle_blob_hex } = resp else {
            return Err(abc_core::Error::Net("unexpected link response".into()));
        };
        let bundle = open_link_bundle(&pairing_secret, &bundle_blob_hex)?;
        let linked_id = Identity::generate_linked(bundle.root_secret, &bundle.display_name);
        let effective_pass = if no_passphrase { None } else { passphrase };
        linked_id.save(data_dir, effective_pass)?;
        let store = Store::open(data_dir, linked_id.storage_key)?;
        let stats = merge_bundle(&store, &bundle.messages, &bundle.peers)?;
        ui.success(&format!(
            "Linked '{}' to your identity {} · synced {} message(s) and {} peer(s)",
            linked_id.display_name,
            &hex::encode(linked_id.root_verifying_key().to_bytes())[..16],
            stats.messages_added,
            stats.peers_merged
        ));
        ui.status("Run `abc history` to see the synced messages.");
        ep.close().await;
        Ok(())
    } else {
        let id = Identity::load(data_dir, passphrase)?;
        let store = Store::open(data_dir, id.storage_key)?;
        let ep = bind_endpoint(&id, relay, vec![ALPN_LINK.to_vec()]).await?;
        let _ = tokio::time::timeout(Duration::from_secs(5), ep.online()).await;

        let mut pairing_secret = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut pairing_secret);
        let addr = ep.addr();
        let link_ticket = LinkTicket {
            endpoint_id: id.endpoint_id().to_string(),
            root_pub_hex: hex::encode(id.root_verifying_key().to_bytes()),
            relay_url: addr.relay_urls().next().map(|u| u.to_string()),
            direct_addrs: addr.ip_addrs().copied().collect(),
            pairing_secret_hex: hex::encode(pairing_secret),
        };
        let encoded = link_ticket.encode()?;
        ui.line(&format!(
            "{} Waiting for a new device to link…",
            ui.paint(Role::Ok, "●")
        ));
        ui.line("On your new device, run:");
        ui.line(&ui.paint(Role::Accent, &format!("  abc link {encoded}")));
        ui.status(
            "Keep this window open until the new device finishes. The link ticket is single-use.",
        );
        if qr {
            ui.line("");
            print_qr(ui, &encoded);
        }

        let incoming = ep
            .accept()
            .await
            .ok_or_else(|| abc_core::Error::Net("endpoint closed".into()))?;
        let conn = incoming
            .await
            .map_err(|e| abc_core::Error::Net(format!("link accept failed: {e}")))?;
        let (mut send, mut recv) = conn
            .accept_bi()
            .await
            .map_err(|e| abc_core::Error::Net(format!("link accept_bi failed: {e}")))?;

        let Some(LinkFrame::Request { device_id, .. }) = read_frame(&mut recv).await? else {
            return Err(abc_core::Error::Net("expected LinkFrame::Request".into()));
        };

        let bundle = LinkBundle {
            root_secret: id.root_secret,
            display_name: id.display_name.clone(),
            messages: store.list_all_messages()?,
            peers: store.list_peers()?,
        };
        let bundle_blob_hex = seal_link_bundle(&pairing_secret, &bundle)?;
        write_frame(&mut send, &LinkFrame::Response { bundle_blob_hex }).await?;
        let _ = send.finish();
        tokio::time::sleep(Duration::from_millis(200)).await;
        ui.success(&format!(
            "Linked new device {device_id} · sent {} message(s)",
            bundle.messages.len()
        ));
        ep.close().await;
        Ok(())
    }
}

fn cmd_agent_add(
    ui: &Ui,
    data_dir: &Path,
    name: String,
    command: Option<String>,
    webhook: Option<String>,
    disclosure: String,
) -> abc_core::Result<()> {
    let backend = match (command, webhook) {
        (Some(c), None) => AgentBackend::Command { command: c },
        (None, Some(url)) => AgentBackend::Webhook { url },
        _ => {
            return Err(abc_core::Error::Agent(
                "specify either --command <cmd> or --webhook <url>".into(),
            ));
        }
    };
    let cfg = AgentConfig {
        name: name.clone(),
        disclosure: disclosure.clone(),
        backend,
    };
    save_agent(data_dir, cfg)?;
    ui.success(&format!(
        "Added agent {} {}",
        ui.paint(Role::Agent, &name),
        ui.paint(Role::Agent, &agent_badge(Some(&disclosure)))
    ));
    ui.status(&format!("Start it with `abc agent run {name}`."));
    Ok(())
}

fn cmd_agent_list(ui: &Ui, data_dir: &Path) -> abc_core::Result<()> {
    let agents = load_agents(data_dir)?;
    if agents.is_empty() {
        ui.line("No agents yet.");
        ui.status(
            "Add one with `abc agent add --name echo-bot --command cat --disclosure Local-Only`.",
        );
        return Ok(());
    }
    let name_w = agents
        .iter()
        .map(|a| ui::display_width(&a.name))
        .max()
        .unwrap_or(0)
        .max(4);
    let badge_w = agents
        .iter()
        .map(|a| ui::display_width(&agent_badge(Some(&a.disclosure))))
        .max()
        .unwrap_or(0);
    for a in &agents {
        let backend = match &a.backend {
            AgentBackend::Command { command } => format!("command  {command}"),
            AgentBackend::Webhook { url } => format!("webhook  {url}"),
        };
        let name_pad = " ".repeat(name_w - ui::display_width(&a.name) + 2);
        let badge = agent_badge(Some(&a.disclosure));
        let badge_pad = " ".repeat(badge_w - ui::display_width(&badge) + 2);
        ui.line(&format!(
            "{}{name_pad}{}{badge_pad}{}",
            ui.paint(Role::Agent, &a.name),
            ui.paint(Role::Agent, &badge),
            ui.paint(Role::Muted, &backend)
        ));
    }
    Ok(())
}

async fn cmd_agent_run(
    ui: &Ui,
    data_dir: &Path,
    passphrase: Option<&str>,
    relay: Option<&str>,
    name: &str,
) -> abc_core::Result<()> {
    let agent_cfg = find_agent(data_dir, name)?;
    let mut id = Identity::load(data_dir, passphrase)?;
    id.display_name = agent_cfg.name.clone();
    let store = Arc::new(Mutex::new(Store::open(data_dir, id.storage_key)?));

    let ep = bind_endpoint(&id, relay, vec![ALPN_CHAT.to_vec()]).await?;
    let _ = tokio::time::timeout(Duration::from_secs(5), ep.online()).await;
    let ticket = live_share_ticket(&id, &ep, true, Some(agent_cfg.disclosure.clone()));
    let encoded = ticket.encode()?;

    ui.line(&format!(
        "{} Agent {} {} is running · end-to-end encrypted",
        ui.paint(Role::Ok, "●"),
        ui.paint(Role::Agent, &agent_cfg.name),
        ui.paint(Role::Agent, &agent_badge(Some(&agent_cfg.disclosure)))
    ));
    ui.ticket_block(
        "People can chat with it using:",
        &format!("abc chat {encoded}"),
    );
    ui.status("Press Ctrl+C to stop.");

    while let Some(incoming) = ep.accept().await {
        let id_c = id.clone();
        let ticket_c = ticket.clone();
        let cfg_c = agent_cfg.clone();
        let store_c = store.clone();
        tokio::spawn(async move {
            let Ok(conn) = incoming.await else { return };
            let Ok((mut send, mut recv)) = conn.accept_bi().await else {
                return;
            };
            let Ok(Some(ChatFrame::Hello { ticket: peer })) =
                read_frame::<_, ChatFrame>(&mut recv).await
            else {
                return;
            };
            if write_frame(&mut send, &ChatFrame::Hello { ticket: ticket_c })
                .await
                .is_err()
            {
                return;
            }
            while let Ok(Some(frame)) = read_frame::<_, ChatFrame>(&mut recv).await {
                let Ok(msg) = decrypt_incoming_message(&id_c, &peer, &frame) else {
                    continue;
                };
                let _ = store_c.lock().await.save_message(&msg);
                let incoming_req = AgentIncoming {
                    room_id: msg.room_id.clone(),
                    sender_id: msg.sender_id.clone(),
                    sender_name: msg.sender_name.clone(),
                    body: msg.body.clone(),
                };
                let reply_text = match invoke_agent(&cfg_c, &incoming_req).await {
                    Ok(r) if !r.is_empty() => r,
                    Ok(_) => continue,
                    Err(e) => format!("[agent error: {e}]"),
                };
                if let Ok((reply_frame, reply_stored)) = build_encrypted_message(
                    &id_c,
                    &peer,
                    &reply_text,
                    true,
                    Some(cfg_c.disclosure.clone()),
                ) {
                    let _ = store_c.lock().await.save_message(&reply_stored);
                    let _ = write_frame(&mut send, &reply_frame).await;
                }
            }
            let _ = send.finish();
        });
    }
    Ok(())
}

async fn cmd_mailbox_serve(
    ui: &Ui,
    data_dir: &Path,
    passphrase: Option<&str>,
    relay: Option<&str>,
) -> abc_core::Result<()> {
    let id = Identity::load(data_dir, passphrase)?;
    let store = Arc::new(Mutex::new(Store::open(data_dir, id.storage_key)?));

    let ep = bind_endpoint(&id, relay, vec![ALPN_MAILBOX.to_vec()]).await?;
    let _ = tokio::time::timeout(Duration::from_secs(5), ep.online()).await;
    let ticket = live_share_ticket(&id, &ep, false, None);
    ui.line(&format!(
        "{} Blind mailbox is serving · it only stores encrypted blobs it cannot read",
        ui.paint(Role::Ok, "●")
    ));
    ui.ticket_block("Mailbox ticket:", &ticket.encode()?);
    ui.status("Press Ctrl+C to stop.");

    while let Some(incoming) = ep.accept().await {
        let store_c = store.clone();
        tokio::spawn(async move {
            let Ok(conn) = incoming.await else { return };
            let Ok((mut send, mut recv)) = conn.accept_bi().await else {
                return;
            };
            while let Ok(Some(frame)) = read_frame::<_, MailboxFrame>(&mut recv).await {
                match frame {
                    MailboxFrame::Deposit { blob } => {
                        let res = store_c.lock().await.deposit_mailbox_blob(&blob);
                        let reply = match res {
                            Ok(()) => MailboxFrame::Ok,
                            Err(e) => MailboxFrame::Err {
                                message: e.to_string(),
                            },
                        };
                        let _ = write_frame(&mut send, &reply).await;
                    }
                    MailboxFrame::Fetch { recipient_id } => {
                        let res = store_c.lock().await.fetch_mailbox_blobs(&recipient_id);
                        let reply = match res {
                            Ok(items) => MailboxFrame::Batch { items },
                            Err(e) => MailboxFrame::Err {
                                message: e.to_string(),
                            },
                        };
                        let _ = write_frame(&mut send, &reply).await;
                    }
                    MailboxFrame::AckDelete {
                        recipient_id,
                        msg_ids,
                    } => {
                        let _ = store_c
                            .lock()
                            .await
                            .delete_mailbox_blobs(&recipient_id, &msg_ids);
                        let _ = write_frame(&mut send, &MailboxFrame::Ok).await;
                    }
                    _ => {}
                }
            }
            let _ = send.finish();
        });
    }
    Ok(())
}

async fn cmd_mailbox_fetch(
    ui: &Ui,
    data_dir: &Path,
    passphrase: Option<&str>,
    relay: Option<&str>,
    mailbox_ticket_s: &str,
) -> abc_core::Result<()> {
    let id = Identity::load(data_dir, passphrase)?;
    let store = Store::open(data_dir, id.storage_key)?;
    let mb_ticket = ShareTicket::decode(mailbox_ticket_s)?;
    let ep = bind_endpoint(&id, relay, vec![]).await?;
    let _ = tokio::time::timeout(Duration::from_secs(5), ep.online()).await;

    let blobs = mailbox_fetch(
        &ep,
        mb_ticket.endpoint_addr()?,
        &id.endpoint_id().to_string(),
    )
    .await?;
    if blobs.is_empty() {
        ui.status("No pending mailbox messages.");
        ep.close().await;
        return Ok(());
    }

    let peers = store.list_peers()?;
    let mut decrypted = Vec::new();
    let mut skipped = 0;
    for blob in blobs {
        let frame: ChatFrame = serde_json::from_slice(&blob.payload)?;
        if let Some(peer) = peers.iter().find(|p| p.endpoint_id == blob.sender_id) {
            let msg = decrypt_incoming_message(&id, peer, &frame)?;
            store.save_message(&msg)?;
            decrypted.push(msg);
        } else {
            skipped += 1;
            let mut err = std::io::stderr().lock();
            let _ = writeln!(
                err,
                "{} skipped mailbox message {} from unknown sender {}",
                ui::paint(ui.err_color, Role::Warn, "warning:"),
                blob.msg_id,
                blob.sender_id
            );
        }
    }
    let mut printer = MessagePrinter::new(ui, Some(id.endpoint_id().to_string()), &decrypted);
    for m in &decrypted {
        printer.print(ui, m);
    }
    if !decrypted.is_empty() {
        ui.line("");
    }
    ui.success(&format!(
        "Fetched and decrypted {} message(s)",
        decrypted.len()
    ));
    if skipped > 0 {
        ui.status(&format!(
            "{skipped} message(s) came from senders you have not chatted with yet and were skipped."
        ));
    }
    ep.close().await;
    Ok(())
}
