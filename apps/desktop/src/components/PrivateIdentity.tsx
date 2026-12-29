import React, { useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { MyIdInfo } from "../types";
import { CheckIcon, CloseIcon, CopyIcon, LockIcon } from "./Icons";

interface PrivateIdentityProps {
  id: MyIdInfo;
  copied: boolean;
  onCopy: () => void;
  children?: React.ReactNode;
}

export const PrivateIdentity: React.FC<PrivateIdentityProps> = (props) => (
  <IdentityCard key={props.id.ticket} {...props} />
);

const QrImage: React.FC<{ svg: string; enlarged?: boolean }> = ({ svg, enlarged }) => (
  <div
    className={enlarged ? "qr-svg qr-svg-enlarged" : "qr-svg"}
    role="img"
    aria-label="Your AI Bot Chat QR code"
    dangerouslySetInnerHTML={{ __html: svg }}
  />
);

const EnlargedQr: React.FC<{ svg: string; onClose: () => void; onHide: () => void }> = ({
  svg,
  onClose,
  onHide,
}) => {
  const titleId = useId();
  const dialogRef = useRef<HTMLDivElement>(null);
  const closeRef = useRef<HTMLButtonElement>(null);
  const pressedBackdrop = useRef(false);
  const closeHandler = useRef(onClose);
  closeHandler.current = onClose;

  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    closeRef.current?.focus();

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        closeHandler.current();
        return;
      }
      if (e.key === "Tab" && dialogRef.current) {
        const focusable = Array.from(
          dialogRef.current.querySelectorAll<HTMLElement>("button:not(:disabled)")
        );
        if (focusable.length === 0) return;
        const first = focusable[0];
        const last = focusable[focusable.length - 1];
        const active = document.activeElement;
        if (!dialogRef.current.contains(active)) {
          e.preventDefault();
          first.focus();
        } else if (e.shiftKey && active === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && active === last) {
          e.preventDefault();
          first.focus();
        }
      }
    };

    document.addEventListener("keydown", onKeyDown, true);
    return () => {
      document.removeEventListener("keydown", onKeyDown, true);
      if (previous?.isConnected) previous.focus();
    };
  }, []);

  return createPortal(
    <div
      className="modal-backdrop qr-modal-backdrop"
      onPointerDown={(e) => {
        pressedBackdrop.current = e.target === e.currentTarget;
      }}
      onClick={(e) => {
        e.stopPropagation();
        if (pressedBackdrop.current && e.target === e.currentTarget) onClose();
        pressedBackdrop.current = false;
      }}
    >
      <div
        ref={dialogRef}
        className="modal-card qr-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <div className="modal-header">
          <h2 id={titleId}>Your QR code</h2>
          <button
            ref={closeRef}
            type="button"
            className="icon-btn"
            onClick={onClose}
            aria-label="Close enlarged QR code"
          >
            <CloseIcon />
          </button>
        </div>
        <div className="modal-body qr-modal-body">
          <QrImage svg={svg} enlarged />
          <p className="field-hint">Scan this code to connect with you. Hide it before recording your screen.</p>
          <button type="button" className="btn btn-secondary" onClick={onHide}>
            Hide QR
          </button>
        </div>
      </div>
    </div>,
    document.body
  );
};

const IdentityCard: React.FC<PrivateIdentityProps> = ({ id, copied, onCopy, children }) => {
  const [qrVisible, setQrVisible] = useState(false);
  const [ticketVisible, setTicketVisible] = useState(false);
  const [enlarged, setEnlarged] = useState(false);
  const toggleRef = useRef<HTMLButtonElement>(null);
  const focusAfterToggle = useRef(false);

  useEffect(() => {
    if (focusAfterToggle.current) {
      focusAfterToggle.current = false;
      toggleRef.current?.focus();
    }
  }, [qrVisible]);

  const setVisible = (visible: boolean) => {
    focusAfterToggle.current = true;
    setQrVisible(visible);
    setEnlarged(false);
  };

  return (
    <div className="qr-card">
      {qrVisible ? (
        <>
          <QrImage svg={id.qr_svg} />
          <div className="qr-actions">
            <button
              ref={toggleRef}
              type="button"
              className="btn btn-secondary"
              aria-expanded="true"
              onClick={() => setVisible(false)}
            >
              Hide QR
            </button>
            <button type="button" className="btn btn-secondary" onClick={() => setEnlarged(true)}>
              Enlarge QR
            </button>
          </div>
        </>
      ) : (
        <div className="qr-svg qr-hidden">
          <LockIcon size={20} />
          <span>QR code hidden for privacy</span>
          <button
            ref={toggleRef}
            type="button"
            className="btn btn-secondary"
            aria-expanded="false"
            onClick={() => setVisible(true)}
          >
            Reveal QR
          </button>
          <button type="button" className="btn btn-ghost" onClick={() => setEnlarged(true)}>
            Enlarge QR
          </button>
        </div>
      )}

      <div className="private-ticket">
        <div className="ticket-box" title={ticketVisible ? id.ticket : undefined}>
          {ticketVisible ? (
            id.ticket
          ) : (
            <>
              <span aria-hidden="true">abc1:••••••••••••</span>
              <span className="sr-only">Ticket hidden</span>
            </>
          )}
        </div>
        <div className="qr-actions">
          <button
            type="button"
            className="btn btn-ghost btn-compact"
            aria-expanded={ticketVisible}
            onClick={() => setTicketVisible((v) => !v)}
          >
            {ticketVisible ? "Hide ticket" : "Reveal ticket"}
          </button>
          <button type="button" className="btn btn-secondary btn-compact" onClick={onCopy}>
            {copied ? <CheckIcon /> : <CopyIcon />}
            {copied ? "Copied" : "Copy ticket"}
          </button>
        </div>
      </div>

      {children}

      {enlarged && (
        <EnlargedQr
          svg={id.qr_svg}
          onClose={() => setEnlarged(false)}
          onHide={() => {
            setEnlarged(false);
            if (qrVisible) setVisible(false);
            else requestAnimationFrame(() => toggleRef.current?.focus());
          }}
        />
      )}
    </div>
  );
};
