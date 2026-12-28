use std::time::Duration;

use abc_core::identity::{Identity, ShareTicket};
use abc_core::net::{
    build_encrypted_message, decrypt_incoming_message, live_share_ticket, mailbox_deposit,
    mailbox_fetch, open_link_bundle, read_frame, seal_link_bundle, write_frame, ChatFrame,
    LinkFrame, MailboxFrame, ALPN_CHAT, ALPN_LINK, ALPN_MAILBOX,
};
use abc_core::storage::{MailboxBlob, Store};
use abc_core::sync::{merge_bundle, LinkBundle};
use iroh::{endpoint::presets, Endpoint, RelayMode};

#[tokio::test]
async fn two_nodes_exchange_e2ee_messages_and_link_device() {
    let dir_a = std::env::temp_dir().join(format!("abc-int-a-{}", uuid::Uuid::new_v4()));
    let dir_b = std::env::temp_dir().join(format!("abc-int-b-{}", uuid::Uuid::new_v4()));
    let dir_a2 = std::env::temp_dir().join(format!("abc-int-a2-{}", uuid::Uuid::new_v4()));

    let id_a = Identity::generate("Alice");
    let id_b = Identity::generate("Bob");
    let store_a = Store::open(&dir_a, id_a.storage_key).unwrap();
    let store_b = Store::open(&dir_b, id_b.storage_key).unwrap();

    let ep_a = Endpoint::builder(presets::N0)
        .secret_key(id_a.iroh_secret_key())
        .alpns(vec![ALPN_CHAT.to_vec(), ALPN_LINK.to_vec()])
        .relay_mode(RelayMode::Disabled)
        .bind()
        .await
        .unwrap();
    let ep_b = Endpoint::builder(presets::N0)
        .secret_key(id_b.iroh_secret_key())
        .alpns(vec![ALPN_CHAT.to_vec()])
        .relay_mode(RelayMode::Disabled)
        .bind()
        .await
        .unwrap();

    let ticket_a = live_share_ticket(&id_a, &ep_a, false, None);
    let ticket_b = live_share_ticket(&id_b, &ep_b, false, None);

    let id_b_clone = id_b.clone();
    let ticket_b_clone = ticket_b.clone();
    let bob_task = tokio::spawn(async move {
        let incoming = tokio::time::timeout(Duration::from_secs(10), ep_b.accept())
            .await
            .expect("accept timeout")
            .expect("endpoint closed");
        let conn = incoming.await.unwrap();
        let (mut send, mut recv) = conn.accept_bi().await.unwrap();

        let peer_ticket = match read_frame::<_, ChatFrame>(&mut recv)
            .await
            .unwrap()
            .unwrap()
        {
            ChatFrame::Hello { ticket } => ticket,
            other => panic!("expected Hello, got {other:?}"),
        };
        write_frame(
            &mut send,
            &ChatFrame::Hello {
                ticket: ticket_b_clone,
            },
        )
        .await
        .unwrap();

        let frame = read_frame::<_, ChatFrame>(&mut recv)
            .await
            .unwrap()
            .unwrap();
        let msg = decrypt_incoming_message(&id_b_clone, &peer_ticket, &frame).unwrap();
        assert_eq!(msg.body, "Hello Bob, end-to-end encrypted!");
        store_b.save_message(&msg).unwrap();

        let (reply_frame, reply_stored) = build_encrypted_message(
            &id_b_clone,
            &peer_ticket,
            "Hi Alice, loud and clear!",
            false,
            None,
        )
        .unwrap();
        store_b.save_message(&reply_stored).unwrap();
        write_frame(&mut send, &reply_frame).await.unwrap();
        let _ = send.finish();

        tokio::time::sleep(Duration::from_millis(200)).await;
        ep_b.close().await;
        store_b.list_all_messages().unwrap()
    });

    let conn = tokio::time::timeout(
        Duration::from_secs(10),
        ep_a.connect(ticket_b.endpoint_addr().unwrap(), ALPN_CHAT),
    )
    .await
    .expect("connect timeout")
    .unwrap();
    let (mut send, mut recv) = conn.open_bi().await.unwrap();

    write_frame(
        &mut send,
        &ChatFrame::Hello {
            ticket: ticket_a.clone(),
        },
    )
    .await
    .unwrap();
    let peer_ticket = match read_frame::<_, ChatFrame>(&mut recv)
        .await
        .unwrap()
        .unwrap()
    {
        ChatFrame::Hello { ticket } => ticket,
        other => panic!("expected Hello, got {other:?}"),
    };
    store_a.save_peer(&peer_ticket).unwrap();

    let (msg_frame, msg_stored) = build_encrypted_message(
        &id_a,
        &peer_ticket,
        "Hello Bob, end-to-end encrypted!",
        false,
        None,
    )
    .unwrap();
    store_a.save_message(&msg_stored).unwrap();
    write_frame(&mut send, &msg_frame).await.unwrap();

    let reply_frame = read_frame::<_, ChatFrame>(&mut recv)
        .await
        .unwrap()
        .unwrap();
    let reply = decrypt_incoming_message(&id_a, &peer_ticket, &reply_frame).unwrap();
    assert_eq!(reply.body, "Hi Alice, loud and clear!");
    store_a.save_message(&reply).unwrap();
    let _ = send.finish();

    let bob_msgs = bob_task.await.unwrap();
    assert_eq!(bob_msgs.len(), 2);
    assert_eq!(store_a.list_all_messages().unwrap().len(), 2);

    let pairing_secret = [9u8; 32];
    let link_addr = ep_a.addr();
    let bundle = LinkBundle {
        root_secret: id_a.root_secret,
        display_name: id_a.display_name.clone(),
        messages: store_a.list_all_messages().unwrap(),
        peers: store_a.list_peers().unwrap(),
    };

    let ep_a_link = ep_a.clone();
    let primary_link = tokio::spawn(async move {
        let incoming = ep_a_link.accept().await.unwrap();
        let conn = incoming.await.unwrap();
        let (mut send, mut recv) = conn.accept_bi().await.unwrap();
        let req = read_frame::<_, LinkFrame>(&mut recv)
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(req, LinkFrame::Request { .. }));
        let sealed = seal_link_bundle(&pairing_secret, &bundle).unwrap();
        write_frame(
            &mut send,
            &LinkFrame::Response {
                bundle_blob_hex: sealed,
            },
        )
        .await
        .unwrap();
        let _ = send.finish();
        tokio::time::sleep(Duration::from_millis(150)).await;
    });

    let temp_id = Identity::generate("Alice-Laptop");
    let ep_a2 = Endpoint::builder(presets::N0)
        .secret_key(temp_id.iroh_secret_key())
        .relay_mode(RelayMode::Disabled)
        .bind()
        .await
        .unwrap();
    let conn2 = ep_a2.connect(link_addr, ALPN_LINK).await.unwrap();
    let (mut send2, mut recv2) = conn2.open_bi().await.unwrap();
    write_frame(
        &mut send2,
        &LinkFrame::Request {
            device_id: temp_id.device_id.clone(),
            proof_blob_hex: hex::encode([1u8; 8]),
        },
    )
    .await
    .unwrap();
    let resp = read_frame::<_, LinkFrame>(&mut recv2)
        .await
        .unwrap()
        .unwrap();
    let LinkFrame::Response { bundle_blob_hex } = resp else {
        panic!("expected LinkFrame::Response");
    };
    let received_bundle = open_link_bundle(&pairing_secret, &bundle_blob_hex).unwrap();
    let linked_id =
        Identity::generate_linked(received_bundle.root_secret, received_bundle.display_name);
    assert_eq!(linked_id.root_verifying_key(), id_a.root_verifying_key());
    let store_a2 = Store::open(&dir_a2, linked_id.storage_key).unwrap();
    let stats = merge_bundle(&store_a2, &received_bundle.messages, &received_bundle.peers).unwrap();
    assert_eq!(stats.messages_added, 2);
    assert_eq!(stats.peers_merged, 1);

    primary_link.await.unwrap();
    ep_a2.close().await;
    ep_a.close().await;

    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
    let _ = std::fs::remove_dir_all(&dir_a2);
}

#[tokio::test]
async fn blind_mailbox_deposit_and_fetch() {
    let dir_mb = std::env::temp_dir().join(format!("abc-mb-{}", uuid::Uuid::new_v4()));
    let id_mb = Identity::generate("Mailbox");
    let id_sender = Identity::generate("Sender");
    let store_mb = Store::open(&dir_mb, id_mb.storage_key).unwrap();

    let ep_mb = Endpoint::builder(presets::N0)
        .secret_key(id_mb.iroh_secret_key())
        .alpns(vec![ALPN_MAILBOX.to_vec()])
        .relay_mode(RelayMode::Disabled)
        .bind()
        .await
        .unwrap();
    let mb_addr = ep_mb.addr();

    let ep_mb_srv = ep_mb.clone();
    let srv = tokio::spawn(async move {
        for _ in 0..2 {
            let incoming = ep_mb_srv.accept().await.unwrap();
            let conn = incoming.await.unwrap();
            let (mut send, mut recv) = conn.accept_bi().await.unwrap();
            while let Ok(Some(frame)) = read_frame::<_, MailboxFrame>(&mut recv).await {
                match frame {
                    MailboxFrame::Deposit { blob } => {
                        store_mb.deposit_mailbox_blob(&blob).unwrap();
                        write_frame(&mut send, &MailboxFrame::Ok).await.unwrap();
                    }
                    MailboxFrame::Fetch { recipient_id } => {
                        let items = store_mb.fetch_mailbox_blobs(&recipient_id).unwrap();
                        write_frame(&mut send, &MailboxFrame::Batch { items })
                            .await
                            .unwrap();
                    }
                    MailboxFrame::AckDelete {
                        recipient_id,
                        msg_ids,
                    } => {
                        store_mb
                            .delete_mailbox_blobs(&recipient_id, &msg_ids)
                            .unwrap();
                        write_frame(&mut send, &MailboxFrame::Ok).await.unwrap();
                    }
                    _ => {}
                }
            }
            let _ = send.finish();
        }
    });

    let ep_client = Endpoint::builder(presets::N0)
        .secret_key(id_sender.iroh_secret_key())
        .relay_mode(RelayMode::Disabled)
        .bind()
        .await
        .unwrap();

    let blob = MailboxBlob {
        msg_id: "offline-1".into(),
        recipient_id: "bob-endpoint".into(),
        sender_id: id_sender.endpoint_id().to_string(),
        created_at_ms: 12345,
        payload: b"opaque-e2ee-ciphertext".to_vec(),
    };
    mailbox_deposit(&ep_client, mb_addr.clone(), blob.clone())
        .await
        .unwrap();
    let fetched = mailbox_fetch(&ep_client, mb_addr, "bob-endpoint")
        .await
        .unwrap();
    assert_eq!(fetched, vec![blob]);

    srv.await.unwrap();
    ep_client.close().await;
    ep_mb.close().await;
    let _ = ShareTicket::decode;
    let _ = std::fs::remove_dir_all(&dir_mb);
}
