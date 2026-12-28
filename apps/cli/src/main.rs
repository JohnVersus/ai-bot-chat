//! abc: the AI Bot Chat command-line client and personal mailbox daemon.

#![forbid(unsafe_code)]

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
use abc_core::storage::{MailboxBlob, Store, StoredMessage};
use abc_core::sync::{merge_bundle, LinkBundle};
use clap::{Parser, Subcommand};
use qrcode::render::unicode;
use qrcode::QrCode;
use rand::RngCore;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::Mutex;

/// AI Bot Chat command-line client and personal mailbox daemon.
#[derive(Debug, Parser)]
#[command(name = "abc", version, about, long_about = None)]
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

fn format_message(msg: &StoredMessage) -> String {
    let ts = chrono::DateTime::from_timestamp_millis(msg.timestamp_ms)
        .map(|dt| dt.format("%H:%M:%S").to_string())
        .unwrap_or_else(|| "??:??:??".into());
    if msg.is_agent {
        let badge = msg.agent_disclosure.as_deref().unwrap_or("Agent");
        format!("[{ts}] [AGENT | {badge}] {}: {}", msg.sender_name, msg.body)
    } else {
        format!("[{ts}] {}: {}", msg.sender_name, msg.body)
    }
}

fn print_qr(data: &str) {
    if let Ok(code) = QrCode::new(data.as_bytes()) {
        let img = code
            .render::<unicode::Dense1x2>()
            .dark_color(unicode::Dense1x2::Light)
            .light_color(unicode::Dense1x2::Dark)
            .build();
        println!("{img}");
    }
}

fn resolve_data_dir(cli: &Cli) -> PathBuf {
    cli.data_dir.clone().unwrap_or_else(default_data_dir)
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli).await {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

async fn run(cli: Cli) -> abc_core::Result<()> {
    let data_dir = resolve_data_dir(&cli);
    let relay = cli.relay.as_deref();
    let passphrase = cli.passphrase.as_deref();

    match cli.command {
        Command::Init {
            name,
            no_passphrase,
            force,
        } => cmd_init(&data_dir, &name, passphrase, no_passphrase, force),
        Command::Id { qr, offline } => cmd_id(&data_dir, passphrase, relay, qr, offline).await,
        Command::Link {
            ticket,
            qr,
            no_passphrase,
        } => cmd_link(&data_dir, passphrase, relay, ticket, qr, no_passphrase).await,
        Command::Chat {
            ticket,
            mailbox,
            send,
        } => cmd_chat(&data_dir, passphrase, relay, ticket, mailbox, send).await,
        Command::History => cmd_history(&data_dir, passphrase),
        Command::Agent { command } => match command {
            AgentCommand::Add {
                name,
                command,
                webhook,
                disclosure,
            } => cmd_agent_add(&data_dir, name, command, webhook, disclosure),
            AgentCommand::List => cmd_agent_list(&data_dir),
            AgentCommand::Run { name } => cmd_agent_run(&data_dir, passphrase, relay, &name).await,
        },
        Command::Mailbox { command } => match command {
            MailboxCommand::Serve => cmd_mailbox_serve(&data_dir, passphrase, relay).await,
            MailboxCommand::Fetch { mailbox_ticket } => {
                cmd_mailbox_fetch(&data_dir, passphrase, relay, &mailbox_ticket).await
            }
        },
    }
}

fn cmd_init(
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
    println!(
        "Initialized identity '{}' in {}",
        id.display_name,
        data_dir.display()
    );
    println!("Endpoint ID: {}", id.endpoint_id());
    println!("Device ID:   {}", id.device_id);
    if effective_pass.is_some() {
        println!("Protection:  Argon2id passphrase + XChaCha20-Poly1305");
    } else {
        println!("Protection:  local 0600 keyfile + XChaCha20-Poly1305");
    }
    Ok(())
}

async fn cmd_id(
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
    println!("Name:        {}", id.display_name);
    println!("Endpoint ID: {}", id.endpoint_id());
    println!("Device ID:   {}", id.device_id);
    if let Some(ref r) = ticket.relay_url {
        println!("Relay:       {r}");
    }
    println!("Ticket:      {encoded}");
    if qr {
        println!();
        print_qr(&encoded);
    }
    Ok(())
}

fn cmd_history(data_dir: &Path, passphrase: Option<&str>) -> abc_core::Result<()> {
    let id = Identity::load(data_dir, passphrase)?;
    let store = Store::open(data_dir, id.storage_key)?;
    let msgs = store.list_all_messages()?;
    if msgs.is_empty() {
        println!("No messages stored yet.");
        return Ok(());
    }
    for m in msgs {
        println!("{}", format_message(&m));
    }
    Ok(())
}

async fn cmd_chat(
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
        let room_id =
            crypto::room_id_for_pair(&id.endpoint_id().to_string(), &peer_ticket.endpoint_id);
        {
            let prev = store.lock().await.list_room_messages(&room_id)?;
            for m in prev {
                println!("{}", format_message(&m));
            }
        }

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
                    println!("Peer offline — deposited E2EE message to mailbox.");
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

        if remote_ticket.is_agent {
            let badge = remote_ticket.agent_disclosure.as_deref().unwrap_or("Agent");
            println!(
                "Connected (E2EE) to [AGENT | {badge}] {}. Type messages and press Enter.",
                remote_ticket.display_name
            );
        } else {
            println!(
                "Connected (E2EE) to {}. Type messages and press Enter.",
                remote_ticket.display_name
            );
        }

        if let Some(body) = single_send {
            let (frame, stored) = build_encrypted_message(&id, &remote_ticket, &body, false, None)?;
            write_frame(&mut send, &frame).await?;
            store.lock().await.save_message(&stored)?;
            println!("{}", format_message(&stored));
            if let Ok(Ok(Some(reply_frame))) = tokio::time::timeout(
                Duration::from_secs(5),
                read_frame::<_, ChatFrame>(&mut recv),
            )
            .await
            {
                let reply = decrypt_incoming_message(&id, &remote_ticket, &reply_frame)?;
                store.lock().await.save_message(&reply)?;
                println!("{}", format_message(&reply));
            }
            let _ = send.finish();
            ep.close().await;
            return Ok(());
        }

        run_interactive_chat(id, remote_ticket, store, send, recv).await?;
        ep.close().await;
        Ok(())
    } else {
        let encoded = my_ticket.encode()?;
        println!("Listening for incoming E2EE chats...");
        println!("Share this ticket with your peer:");
        println!("{encoded}");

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
        println!(
            "Peer connected (E2EE): {}. Type messages and press Enter.",
            remote_ticket.display_name
        );

        run_interactive_chat(id, remote_ticket, store, send, recv).await?;
        ep.close().await;
        Ok(())
    }
}

async fn run_interactive_chat(
    id: Identity,
    remote_ticket: ShareTicket,
    store: Arc<Mutex<Store>>,
    mut send: iroh::endpoint::SendStream,
    mut recv: iroh::endpoint::RecvStream,
) -> abc_core::Result<()> {
    let id_recv = id.clone();
    let peer_recv = remote_ticket.clone();
    let store_recv = store.clone();

    let recv_task = tokio::spawn(async move {
        while let Ok(Some(frame)) = read_frame::<_, ChatFrame>(&mut recv).await {
            match decrypt_incoming_message(&id_recv, &peer_recv, &frame) {
                Ok(msg) => {
                    let _ = store_recv.lock().await.save_message(&msg);
                    println!("{}", format_message(&msg));
                }
                Err(e) => eprintln!("[decrypt error: {e}]"),
            }
        }
    });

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
        println!("{}", format_message(&stored));
    }

    let _ = send.finish();
    recv_task.abort();
    Ok(())
}

async fn cmd_link(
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
        println!(
            "Linked device '{}' to root identity {}. Synced {} messages and {} peers.",
            linked_id.display_name,
            &hex::encode(linked_id.root_verifying_key().to_bytes())[..16],
            stats.messages_added,
            stats.peers_merged
        );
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
        println!("Run this on your new device:");
        println!("  abc link {encoded}");
        if qr {
            println!();
            print_qr(&encoded);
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
        println!(
            "Linked new device {device_id} and sent {} messages.",
            bundle.messages.len()
        );
        ep.close().await;
        Ok(())
    }
}

fn cmd_agent_add(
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
    println!("Added agent '{name}' (disclosure: {disclosure}).");
    println!("Start it with: abc agent run {name}");
    Ok(())
}

fn cmd_agent_list(data_dir: &Path) -> abc_core::Result<()> {
    let agents = load_agents(data_dir)?;
    if agents.is_empty() {
        println!("No agents configured. Add one with abc agent add.");
        return Ok(());
    }
    for a in agents {
        println!("- {} [AGENT | {}] ({:?})", a.name, a.disclosure, a.backend);
    }
    Ok(())
}

async fn cmd_agent_run(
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

    println!(
        "Agent '{}' running [AGENT | {}]",
        agent_cfg.name, agent_cfg.disclosure
    );
    println!("Chat with it using:\n  abc chat {encoded}");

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
    data_dir: &Path,
    passphrase: Option<&str>,
    relay: Option<&str>,
) -> abc_core::Result<()> {
    let id = Identity::load(data_dir, passphrase)?;
    let store = Arc::new(Mutex::new(Store::open(data_dir, id.storage_key)?));

    let ep = bind_endpoint(&id, relay, vec![ALPN_MAILBOX.to_vec()]).await?;
    let _ = tokio::time::timeout(Duration::from_secs(5), ep.online()).await;
    let ticket = live_share_ticket(&id, &ep, false, None);
    println!("Blind mailbox serving (stores opaque E2EE blobs only).");
    println!("Mailbox ticket:\n{}", ticket.encode()?);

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
        println!("No pending mailbox messages.");
        ep.close().await;
        return Ok(());
    }

    let peers = store.list_peers()?;
    let mut decrypted_count = 0;
    for blob in blobs {
        let frame: ChatFrame = serde_json::from_slice(&blob.payload)?;
        if let Some(peer) = peers.iter().find(|p| p.endpoint_id == blob.sender_id) {
            let msg = decrypt_incoming_message(&id, peer, &frame)?;
            store.save_message(&msg)?;
            println!("{}", format_message(&msg));
            decrypted_count += 1;
        } else {
            eprintln!(
                "Skipped mailbox blob {} from unknown sender {}",
                blob.msg_id, blob.sender_id
            );
        }
    }
    println!("Fetched and decrypted {decrypted_count} message(s).");
    ep.close().await;
    Ok(())
}
