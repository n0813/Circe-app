//! Plan B para las apps del catálogo que no están en el origen `winget`.
//!
//! - [`Fallback::Store`]: hay paquete en Microsoft Store y Circe lo instala con
//!   `winget install --source msstore --id <id>` (sin permisos de administrador).
//! - [`Fallback::Web`]: no hay paquete automático; Circe abre la página oficial
//!   de descarga en el navegador para instalarla a mano.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fallback {
    /// Identificador de Microsoft Store (p. ej. `9NKSQGP7F2NH`).
    Store(&'static str),
    /// Página oficial de descarga.
    Web(&'static str),
}

/// Plan B de una app del catálogo (`None` si no hay alternativa conocida).
pub fn fallback(app_id: &str) -> Option<Fallback> {
    Some(match app_id {
        // ── Microsoft Store ────────────────────────────────────────────
        "whatsapp" => Fallback::Store("9NKSQGP7F2NH"),
        "line" => Fallback::Store("XPFCC4CD725961"),
        "musicbee" => Fallback::Store("9P4CLT2RJ1RS"),
        "perplexity" => Fallback::Store("XPFFVLPJRVQTKM"),
        // ── Página oficial de descarga ─────────────────────────────────
        "filezilla" => Fallback::Web("https://filezilla-project.org/download.php?type=client"),
        "cccp" => Fallback::Web("https://www.cccp-project.net/"),
        "davinci-resolve" => {
            Fallback::Web("https://www.blackmagicdesign.com/products/davinciresolve")
        }
        "equalizer-apo" => Fallback::Web("https://sourceforge.net/projects/equalizerapo/"),
        "ghostscript" => Fallback::Web("https://ghostscript.com/releases/gsdnld.html"),
        "resilio-sync" => Fallback::Web("https://www.resilio.com/sync/download/"),
        "avast" => Fallback::Web("https://www.avast.com/free-antivirus-download"),
        "avg" => Fallback::Web("https://www.avg.com/en-us/free-antivirus-download"),
        "spybot-2" => {
            Fallback::Web("https://www.safer-networking.org/products/spybot-free-edition/")
        }
        "avira" => Fallback::Web("https://www.avira.com/en/free-antivirus"),
        "kaspersky" => Fallback::Web("https://www.kaspersky.com/downloads/free-antivirus"),
        "rustdesk" => Fallback::Web("https://rustdesk.com/download"),
        "cdburnerxp" => Fallback::Web("https://cdburnerxp.se/en/download"),
        _ => return None,
    })
}
