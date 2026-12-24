//! E-Mails über einen eigenen SMTP-Zugang. Ohne Einrichtung verschickt die App nichts; Anfragen stehen trotzdem in der Verwaltung.
use crate::{geheim, umgebung};
use lettre::message::{Mailbox, header::ContentType};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

pub struct Post { weg: AsyncSmtpTransport<Tokio1Executor>, von: Mailbox, admin: Option<Mailbox> }

impl Post {
    pub fn aus_umgebung() -> Option<Self> {
        let host = umgebung("SMTP_HOST", "");
        if host.is_empty() { return None; }
        let von = umgebung("MAIL_VON", "").parse().inspect_err(|_| eprintln!("MAIL_VON ist keine E-Mail-Adresse, es gehen keine E-Mails raus.")).ok()?;
        let port: u16 = umgebung("SMTP_PORT", "465").parse().unwrap_or(465);
        // Immer verschlüsselt: 465 von Anfang an, sonst mit STARTTLS.
        let weg = if port == 465 { AsyncSmtpTransport::<Tokio1Executor>::relay(&host) } else { AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host) }.inspect_err(|e| eprintln!("SMTP: {e}")).ok()?;
        Some(Self { weg: weg.port(port).credentials(Credentials::new(umgebung("SMTP_NUTZER", ""), geheim("SMTP_PASSWORT"))).build(), von, admin: umgebung("MAIL_ADMIN", "").parse().ok() })
    }

    pub fn an_admin(&self, betreff: &str, text: &str) { if let Some(a) = &self.admin { self.schicke(a.clone(), betreff, text); } }

    pub fn sende(&self, an: &str, betreff: &str, text: &str) { if let Ok(a) = an.parse() { self.schicke(a, betreff, text); } }

    /// Im Hintergrund: Eine hängende E-Mail hält niemanden auf.
    fn schicke(&self, an: Mailbox, betreff: &str, text: &str) {
        let Ok(brief) = Message::builder().from(self.von.clone()).to(an).subject(betreff).header(ContentType::TEXT_PLAIN).body(text.to_string()) else { return };
        let weg = self.weg.clone();
        // Ohne Adresse und Wortlaut des Servers, der sie nennen könnte.
        tokio::spawn(async move { if weg.send(brief).await.is_err() { eprintln!("Eine E-Mail ließ sich nicht verschicken. SMTP-Einstellungen prüfen."); } });
    }
}
