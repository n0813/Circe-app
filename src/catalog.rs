//! Catálogo de programas esenciales (datos mock).
//!
//! Lista estilo Ninite ampliada: 324 programas en 20 categorías. Incluye los
//! 189 de la lista de referencia original y 135 añadidos para completar el
//! catálogo. Los datos (nombres y colores) son de ejemplo: de momento la UI
//! solo simula la instalación. Los iconos reales viven en `assets/icons/`
//! (ver `src/icons.rs`).

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Category {
    All,
    WebBrowsers,
    Messaging,
    Media,
    Documents,
    OnlineStorage,
    DeveloperTools,
    DotNet,
    VcRedist,
    Java,
    Imaging,
    Security,
    Compression,
    Utilities,
    Hardware,
    Ai,
    Gaming,
    Productivity,
    Other,
    Printing3D,
    FileSharing,
}

impl Category {
    /// Orden en el que se muestran las categorías en la barra lateral.
    pub const ALL: [Category; 21] = [
        Category::All,
        Category::WebBrowsers,
        Category::Messaging,
        Category::Media,
        Category::Documents,
        Category::OnlineStorage,
        Category::DeveloperTools,
        Category::DotNet,
        Category::VcRedist,
        Category::Java,
        Category::Imaging,
        Category::Security,
        Category::Compression,
        Category::Utilities,
        Category::Hardware,
        Category::Ai,
        Category::Gaming,
        Category::Productivity,
        Category::Other,
        Category::Printing3D,
        Category::FileSharing,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::All => "Todos",
            Category::WebBrowsers => "Navegadores",
            Category::Messaging => "Mensajería",
            Category::Media => "Multimedia",
            Category::Documents => "Documentos",
            Category::OnlineStorage => "Almacenamiento",
            Category::DeveloperTools => "Desarrollo",
            Category::DotNet => ".NET",
            Category::VcRedist => "Redistribuibles VC++",
            Category::Java => "Java",
            Category::Imaging => "Diseño e imagen",
            Category::Security => "Seguridad",
            Category::Compression => "Compresión",
            Category::Utilities => "Utilidades",
            Category::Hardware => "Hardware y diagnóstico",
            Category::Ai => "Inteligencia artificial",
            Category::Gaming => "Juegos",
            Category::Productivity => "Productividad",
            Category::Other => "Otros",
            Category::Printing3D => "Impresión 3D",
            Category::FileSharing => "Compartir archivos",
        }
    }

    /// Color neón de la categoría (tira de las tarjetas, acento del sidebar).
    pub fn accent(self) -> u32 {
        match self {
            Category::All => 0x22f4ff,
            Category::WebBrowsers => 0x22f4ff,
            Category::Messaging => 0xff2e88,
            Category::Media => 0xb57bff,
            Category::Documents => 0xf5e642,
            Category::OnlineStorage => 0x39ff88,
            Category::DeveloperTools => 0x3d9bff,
            Category::DotNet => 0xa78bfa,
            Category::VcRedist => 0x8f8bff,
            Category::Java => 0xffa53d,
            Category::Imaging => 0xff5cc8,
            Category::Security => 0xff4d5e,
            Category::Compression => 0xffc857,
            Category::Utilities => 0x2ee6c8,
            Category::Hardware => 0x6ee7ff,
            Category::Ai => 0x00ffd5,
            Category::Gaming => 0xff4fd8,
            Category::Productivity => 0x7ee787,
            Category::Other => 0x9aa7ff,
            Category::Printing3D => 0x3dffb0,
            Category::FileSharing => 0x4d9fff,
        }
    }

    /// Identificador estable para los elementos de GPUI.
    pub fn element_id(self) -> &'static str {
        match self {
            Category::All => "cat-all",
            Category::WebBrowsers => "cat-web",
            Category::Messaging => "cat-messaging",
            Category::Media => "cat-media",
            Category::Documents => "cat-documents",
            Category::OnlineStorage => "cat-storage",
            Category::DeveloperTools => "cat-dev",
            Category::DotNet => "cat-dotnet",
            Category::VcRedist => "cat-vcredist",
            Category::Java => "cat-java",
            Category::Imaging => "cat-imaging",
            Category::Security => "cat-security",
            Category::Compression => "cat-compression",
            Category::Utilities => "cat-utilities",
            Category::Hardware => "cat-hardware",
            Category::Ai => "cat-ai",
            Category::Gaming => "cat-gaming",
            Category::Productivity => "cat-productivity",
            Category::Other => "cat-other",
            Category::Printing3D => "cat-3d",
            Category::FileSharing => "cat-filesharing",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Software {
    /// Identificador interno (también se usa como id del elemento en GPUI y
    /// como nombre del icono en `assets/icons/<id>.png`).
    pub id: &'static str,
    pub name: &'static str,
    pub category: Category,
    /// Color de marca en formato `0xRRGGBB` (tiñe el monograma si la app no
    /// tiene icono propio y se usa como acento en la interfaz).
    pub color: u32,
}

macro_rules! app {
    ($id:literal, $name:literal, $category:ident, $color:expr) => {
        Software {
            id: $id,
            name: $name,
            category: Category::$category,
            color: $color,
        }
    };
}

/// Selección inicial de la demo: las 4 apps que aparecen marcadas en la
/// captura de referencia (Firefox, 7-Zip, Evernote y Epic Games Launcher).
pub const INITIAL_SELECTION: &[&str] = &["firefox", "7zip", "evernote", "epic-games"];

pub const SOFTWARE: &[Software] = &[
    // ── Navegadores ────────────────────────────────────────────────────
    app!("chrome", "Chrome", WebBrowsers, 0x4285f4),
    app!("firefox", "Firefox", WebBrowsers, 0xff7139),
    app!("edge", "Edge", WebBrowsers, 0x0ea5e9),
    app!("brave", "Brave", WebBrowsers, 0xfb542b),
    app!("opera", "Opera", WebBrowsers, 0xff1b2d),
    app!("vivaldi", "Vivaldi", WebBrowsers, 0xef3939),
    app!(
        "perplexity-comet",
        "Perplexity Comet",
        WebBrowsers,
        0x20b8cd
    ),
    app!("arc", "Arc", WebBrowsers, 0xff5ce1),
    app!("tor-browser", "Tor Browser", WebBrowsers, 0x7d4698),
    app!("chromium", "Chromium", WebBrowsers, 0x5aa9ff),
    app!("waterfox", "Waterfox", WebBrowsers, 0x2f7de1),
    app!("librewolf", "LibreWolf", WebBrowsers, 0x5f8cff),
    // ── Mensajería ─────────────────────────────────────────────────────
    app!("zoom", "Zoom", Messaging, 0x2d8cff),
    app!("teams", "Teams", Messaging, 0x6264a7),
    app!("whatsapp", "WhatsApp", Messaging, 0x25d366),
    app!("discord", "Discord", Messaging, 0x5865f2),
    app!("telegram", "Telegram", Messaging, 0x2aabee),
    app!("thunderbird", "Thunderbird", Messaging, 0x0a84ff),
    app!("slack", "Slack", Messaging, 0x611f69),
    app!("pidgin", "Pidgin", Messaging, 0x7b68ee),
    app!("trillian", "Trillian", Messaging, 0x3b82f6),
    app!("signal", "Signal", Messaging, 0x3a76f0),
    app!("element", "Element", Messaging, 0x0dbd8b),
    app!("mattermost", "Mattermost", Messaging, 0x3d5afe),
    app!("viber", "Viber", Messaging, 0x7360f2),
    app!("line", "LINE", Messaging, 0x06c755),
    app!("teamspeak", "TeamSpeak", Messaging, 0x2a6fdb),
    app!("mumble", "Mumble", Messaging, 0x6c7bff),
    // ── Multimedia ─────────────────────────────────────────────────────
    app!("itunes", "iTunes", Media, 0xfa2d48),
    app!("vlc", "VLC", Media, 0xff8800),
    app!("aimp", "AIMP", Media, 0xf97316),
    app!("foobar2000", "foobar2000", Media, 0x64748b),
    app!("winamp", "Winamp", Media, 0xf59e0b),
    app!("musicbee", "MusicBee", Media, 0xfbbf24),
    app!("audacity", "Audacity", Media, 0x3b82f6),
    app!("k-lite-codecs", "K-Lite Codecs", Media, 0xef4444),
    app!("lav-filters", "LAV Filters", Media, 0x6366f1),
    app!("spotify", "Spotify", Media, 0x1db954),
    app!("cccp", "CCCP", Media, 0x0ea5e9),
    app!("mediamonkey", "MediaMonkey", Media, 0xa855f7),
    app!("handbrake", "HandBrake", Media, 0xf59e0b),
    app!("obs-studio", "OBS Studio", Media, 0x8b5cf6),
    app!("shotcut", "Shotcut", Media, 0xf43f5e),
    app!("mpc-hc", "MPC-HC", Media, 0x4f8cff),
    app!("mpc-be", "MPC-BE", Media, 0x6b7cff),
    app!("potplayer", "PotPlayer", Media, 0xffc247),
    app!("mpv", "mpv", Media, 0x7c5cff),
    app!("kodi", "Kodi", Media, 0x17b2e7),
    app!("plex", "Plex", Media, 0xe5a00d),
    app!("jellyfin", "Jellyfin", Media, 0x9b59ff),
    app!("stremio", "Stremio", Media, 0x9b6bff),
    app!("davinci-resolve", "DaVinci Resolve", Media, 0xff4d6d),
    app!("kdenlive", "Kdenlive", Media, 0x22c1c3),
    app!("voicemeeter", "VoiceMeeter", Media, 0x00e0c6),
    app!("equalizer-apo", "Equalizer APO", Media, 0xff9e3d),
    // ── Documentos ─────────────────────────────────────────────────────
    app!("foxit-reader", "Foxit Reader", Documents, 0xf97316),
    app!(
        "pdf-xchange-editor",
        "PDF-XChange Editor",
        Documents,
        0xef4444
    ),
    app!("libreoffice", "LibreOffice", Documents, 0x18a303),
    app!("sumatrapdf", "SumatraPDF", Documents, 0xf59e0b),
    app!("cutepdf", "CutePDF", Documents, 0x0ea5e9),
    app!("pdf24-creator", "PDF24 Creator", Documents, 0xef4444),
    app!("ghostscript", "Ghostscript", Documents, 0x64748b),
    app!("openoffice", "OpenOffice", Documents, 0x0ea5e9),
    app!(
        "onlyoffice",
        "ONLYOFFICE Desktop Editors",
        Documents,
        0xe11d48
    ),
    app!("drawio", "draw.io", Documents, 0xf97316),
    app!("miktex", "MiKTeX", Documents, 0x0d9488),
    app!(
        "acrobat-reader",
        "Adobe Acrobat Reader",
        Documents,
        0xff3b3b
    ),
    app!("calibre", "Calibre", Documents, 0xffb347),
    app!("zotero", "Zotero", Documents, 0xff5a5a),
    app!("pdfgear", "PDFgear", Documents, 0x00e0c6),
    // ── Almacenamiento en la nube ──────────────────────────────────────
    app!("dropbox", "Dropbox", OnlineStorage, 0x0061ff),
    app!(
        "google-drive",
        "Google Drive for Desktop",
        OnlineStorage,
        0x34a853
    ),
    app!("onedrive", "OneDrive", OnlineStorage, 0x0ea5e9),
    app!("sugarsync", "SugarSync", OnlineStorage, 0xf472b6),
    app!("megasync", "MEGAsync", OnlineStorage, 0xff2e2e),
    app!("pcloud", "pCloud", OnlineStorage, 0x00a8ff),
    app!("nextcloud", "Nextcloud", OnlineStorage, 0x0082c9),
    app!("syncthing", "Syncthing", OnlineStorage, 0x14b8ff),
    app!("proton-drive", "Proton Drive", OnlineStorage, 0x8a5cf6),
    app!("resilio-sync", "Resilio Sync", OnlineStorage, 0x16b8a6),
    // ── Desarrollo ─────────────────────────────────────────────────────
    app!("python-x64-3", "Python x64 3", DeveloperTools, 0xffd43b),
    app!("python-arm64-3", "Python arm64 3", DeveloperTools, 0x4b8bbe),
    app!("python-3", "Python 3", DeveloperTools, 0x3776ab),
    app!("python", "Python", DeveloperTools, 0x306998),
    app!("git", "Git", DeveloperTools, 0xf05032),
    app!("github-desktop", "GitHub Desktop", DeveloperTools, 0x8957e5),
    app!("docker-desktop", "Docker Desktop", DeveloperTools, 0x2496ed),
    app!("nodejs-22", "Node.js 22", DeveloperTools, 0x4ade80),
    app!("nodejs-24", "Node.js 24", DeveloperTools, 0x22c55e),
    app!("nodejs-26", "Node.js 26", DeveloperTools, 0x16a34a),
    app!("filezilla", "FileZilla", DeveloperTools, 0xdc2626),
    app!("cyberduck", "Cyberduck", DeveloperTools, 0xfacc15),
    app!("notepadpp", "Notepad++", DeveloperTools, 0x4ade80),
    app!("sublime-text-4", "Sublime Text 4", DeveloperTools, 0xff9800),
    app!("winscp", "WinSCP", DeveloperTools, 0x0ea5e9),
    app!("putty", "PuTTY", DeveloperTools, 0x16a34a),
    app!("winmerge", "WinMerge", DeveloperTools, 0xf59e0b),
    app!("eclipse", "Eclipse", DeveloperTools, 0x7c3aed),
    app!("vscode", "Visual Studio Code", DeveloperTools, 0x38bdf8),
    app!("cursor", "Cursor", DeveloperTools, 0x94a3b8),
    app!("r", "R", DeveloperTools, 0x3b82f6),
    app!("arduino-ide-2", "Arduino IDE 2", DeveloperTools, 0x00979d),
    app!("unity-hub", "Unity Hub", DeveloperTools, 0x64748b),
    app!(
        "windows-terminal",
        "Windows Terminal",
        DeveloperTools,
        0x00d0ff
    ),
    app!("powershell-7", "PowerShell 7", DeveloperTools, 0x5391fe),
    app!("zed", "Zed", DeveloperTools, 0x9b8cff),
    app!("neovim", "Neovim", DeveloperTools, 0x57a143),
    app!("vim", "Vim", DeveloperTools, 0x019733),
    app!("emacs", "Emacs", DeveloperTools, 0x7f5ab6),
    app!(
        "jetbrains-toolbox",
        "JetBrains Toolbox",
        DeveloperTools,
        0xff4d88
    ),
    app!(
        "intellij-idea-ce",
        "IntelliJ IDEA CE",
        DeveloperTools,
        0xfe315d
    ),
    app!("pycharm-ce", "PyCharm CE", DeveloperTools, 0x21d789),
    app!("android-studio", "Android Studio", DeveloperTools, 0x3ddc84),
    app!("postman", "Postman", DeveloperTools, 0xff6c37),
    app!("dbeaver", "DBeaver", DeveloperTools, 0xb07cff),
    app!(
        "mongodb-compass",
        "MongoDB Compass",
        DeveloperTools,
        0x00ed64
    ),
    app!(
        "mysql-workbench",
        "MySQL Workbench",
        DeveloperTools,
        0x4db8ff
    ),
    app!("rustup", "Rustup", DeveloperTools, 0xff7a45),
    app!("go", "Go", DeveloperTools, 0x00add8),
    app!("deno", "Deno", DeveloperTools, 0x5df2b0),
    app!("bun", "Bun", DeveloperTools, 0xfff0c2),
    app!("github-cli", "GitHub CLI", DeveloperTools, 0xb392f9),
    app!("xampp", "XAMPP", DeveloperTools, 0xfb7a24),
    app!("hxd", "HxD", DeveloperTools, 0x8fd3ff),
    app!(
        "db-browser-sqlite",
        "DB Browser for SQLite",
        DeveloperTools,
        0x00c2ff
    ),
    // ── .NET ───────────────────────────────────────────────────────────
    app!("dotnet-481", ".NET 4.8.1", DotNet, 0x9333ea),
    app!(
        "dotnet-desktop-x64-8",
        ".NET Desktop Runtime x64 8",
        DotNet,
        0x512bd4
    ),
    app!(
        "dotnet-desktop-arm64-8",
        ".NET Desktop Runtime arm64 8",
        DotNet,
        0x6d28d9
    ),
    app!(
        "dotnet-desktop-8",
        ".NET Desktop Runtime 8",
        DotNet,
        0x7c3aed
    ),
    app!(
        "dotnet-desktop-x64-9",
        ".NET Desktop Runtime x64 9",
        DotNet,
        0x4f46e5
    ),
    app!(
        "dotnet-desktop-arm64-9",
        ".NET Desktop Runtime arm64 9",
        DotNet,
        0x6366f1
    ),
    app!(
        "dotnet-desktop-9",
        ".NET Desktop Runtime 9",
        DotNet,
        0x818cf8
    ),
    app!(
        "dotnet-desktop-x64-10",
        ".NET Desktop Runtime x64 10",
        DotNet,
        0x7c3aed
    ),
    app!(
        "dotnet-desktop-arm64-10",
        ".NET Desktop Runtime arm64 10",
        DotNet,
        0x8b5cf6
    ),
    app!(
        "dotnet-desktop-10",
        ".NET Desktop Runtime 10",
        DotNet,
        0xa78bfa
    ),
    app!(
        "aspnet-core-x64-8",
        "ASP.NET Core Runtime x64 8",
        DotNet,
        0x8b5cf6
    ),
    app!(
        "aspnet-core-arm64-8",
        "ASP.NET Core Runtime arm64 8",
        DotNet,
        0xa855f7
    ),
    app!("aspnet-core-8", "ASP.NET Core Runtime 8", DotNet, 0xc084fc),
    app!(
        "aspnet-core-x64-9",
        "ASP.NET Core Runtime x64 9",
        DotNet,
        0x7c3aed
    ),
    app!(
        "aspnet-core-arm64-9",
        "ASP.NET Core Runtime arm64 9",
        DotNet,
        0x9333ea
    ),
    app!("aspnet-core-9", "ASP.NET Core Runtime 9", DotNet, 0xa855f7),
    app!(
        "aspnet-core-x64-10",
        "ASP.NET Core Runtime x64 10",
        DotNet,
        0x6d28d9
    ),
    app!(
        "aspnet-core-arm64-10",
        "ASP.NET Core Runtime arm64 10",
        DotNet,
        0x7c3aed
    ),
    app!(
        "aspnet-core-10",
        "ASP.NET Core Runtime 10",
        DotNet,
        0x9333ea
    ),
    app!("vsto-runtime", "VSTO Runtime", DotNet, 0x6366f1),
    app!("edge-webview2", "Edge WebView2", DotNet, 0x0ea5e9),
    app!("dotnet-sdk-x64-8", ".NET SDK x64 8", DotNet, 0x6d28d9),
    app!("dotnet-sdk-x64-9", ".NET SDK x64 9", DotNet, 0x7c3aed),
    app!("dotnet-sdk-x64-10", ".NET SDK x64 10", DotNet, 0x8b5cf6),
    app!(
        "dotnet-runtime-x64-8",
        ".NET Runtime x64 8",
        DotNet,
        0x512bd4
    ),
    app!(
        "dotnet-runtime-x64-9",
        ".NET Runtime x64 9",
        DotNet,
        0x4f46e5
    ),
    app!(
        "dotnet-runtime-x64-10",
        ".NET Runtime x64 10",
        DotNet,
        0x6366f1
    ),
    // ── Redistribuibles VC++ ───────────────────────────────────────────
    app!(
        "vcredist-x64-2015",
        "VC Redist x64 2015+",
        VcRedist,
        0x6366f1
    ),
    app!(
        "vcredist-x86-2015",
        "VC Redist x86 2015+",
        VcRedist,
        0x818cf8
    ),
    app!(
        "vcredist-arm64-2015",
        "VC Redist arm64 2015+",
        VcRedist,
        0xa5b4fc
    ),
    app!(
        "vcredist-x64-2013",
        "VC Redist x64 2013",
        VcRedist,
        0x7c3aed
    ),
    app!(
        "vcredist-x86-2013",
        "VC Redist x86 2013",
        VcRedist,
        0xa78bfa
    ),
    app!(
        "vcredist-x64-2012",
        "VC Redist x64 2012",
        VcRedist,
        0x8b5cf6
    ),
    app!(
        "vcredist-x86-2012",
        "VC Redist x86 2012",
        VcRedist,
        0xc4b5fd
    ),
    app!(
        "vcredist-x64-2010",
        "VC Redist x64 2010",
        VcRedist,
        0x4f46e5
    ),
    app!(
        "vcredist-x86-2010",
        "VC Redist x86 2010",
        VcRedist,
        0x6366f1
    ),
    app!(
        "vcredist-x64-2008",
        "VC Redist x64 2008",
        VcRedist,
        0x64748b
    ),
    app!(
        "vcredist-x86-2008",
        "VC Redist x86 2008",
        VcRedist,
        0x94a3b8
    ),
    app!(
        "vcredist-x64-2005",
        "VC Redist x64 2005",
        VcRedist,
        0x475569
    ),
    app!(
        "vcredist-x86-2005",
        "VC Redist x86 2005",
        VcRedist,
        0x64748b
    ),
    app!("directx-runtime", "DirectX Runtime", VcRedist, 0x00c8ff),
    app!("xna-framework", "XNA Framework 4.0", VcRedist, 0x9b4dff),
    app!("openal", "OpenAL", VcRedist, 0x39d98a),
    // ── Java ───────────────────────────────────────────────────────────
    app!(
        "adopt-java-x64-8",
        "Java (AdoptOpenJDK) x64 8",
        Java,
        0xf89820
    ),
    app!("adopt-java-8", "Java (AdoptOpenJDK) 8", Java, 0xfb923c),
    app!(
        "adopt-java-x64-11",
        "Java (AdoptOpenJDK) x64 11",
        Java,
        0xf89820
    ),
    app!(
        "adopt-java-x64-17",
        "Java (AdoptOpenJDK) x64 17",
        Java,
        0xfb923c
    ),
    app!(
        "adopt-java-x64-21",
        "Java (AdoptOpenJDK) x64 21",
        Java,
        0xf89820
    ),
    app!(
        "adopt-java-x64-25",
        "Java (AdoptOpenJDK) x64 25",
        Java,
        0xfb923c
    ),
    app!(
        "adopt-jdk-x64-8",
        "JDK (AdoptOpenJDK) x64 8",
        Java,
        0xf59e0b
    ),
    app!("adopt-jdk-8", "JDK (AdoptOpenJDK) 8", Java, 0xfbbf24),
    app!(
        "adopt-jdk-x64-11",
        "JDK (AdoptOpenJDK) x64 11",
        Java,
        0xf59e0b
    ),
    app!(
        "adopt-jdk-x64-17",
        "JDK (AdoptOpenJDK) x64 17",
        Java,
        0xfbbf24
    ),
    app!(
        "adopt-jdk-x64-21",
        "JDK (AdoptOpenJDK) x64 21",
        Java,
        0xf59e0b
    ),
    app!(
        "adopt-jdk-x64-25",
        "JDK (AdoptOpenJDK) x64 25",
        Java,
        0xfbbf24
    ),
    app!(
        "corretto-jdk-x64-8",
        "JDK (Amazon Corretto) x64 8",
        Java,
        0xfb923c
    ),
    app!("corretto-jdk-8", "JDK (Amazon Corretto) 8", Java, 0xfdba74),
    app!(
        "corretto-jdk-x64-11",
        "JDK (Amazon Corretto) x64 11",
        Java,
        0xfb923c
    ),
    app!(
        "corretto-jdk-x64-17",
        "JDK (Amazon Corretto) x64 17",
        Java,
        0xfdba74
    ),
    app!(
        "corretto-jdk-x64-21",
        "JDK (Amazon Corretto) x64 21",
        Java,
        0xfb923c
    ),
    app!(
        "corretto-jdk-x64-25",
        "JDK (Amazon Corretto) x64 25",
        Java,
        0xfdba74
    ),
    app!(
        "corretto-jre-x64-8",
        "JRE (Amazon Corretto) x64 8",
        Java,
        0xf97316
    ),
    app!(
        "temurin-jdk-x64-8",
        "JDK (Eclipse Temurin) x64 8",
        Java,
        0xffa726
    ),
    app!(
        "temurin-jdk-x64-11",
        "JDK (Eclipse Temurin) x64 11",
        Java,
        0xffb74d
    ),
    app!(
        "temurin-jdk-x64-17",
        "JDK (Eclipse Temurin) x64 17",
        Java,
        0xff9800
    ),
    app!(
        "temurin-jdk-x64-21",
        "JDK (Eclipse Temurin) x64 21",
        Java,
        0xffa726
    ),
    app!(
        "temurin-jdk-x64-25",
        "JDK (Eclipse Temurin) x64 25",
        Java,
        0xffb74d
    ),
    app!(
        "temurin-jre-x64-8",
        "JRE (Eclipse Temurin) x64 8",
        Java,
        0xffcc80
    ),
    app!(
        "temurin-jre-x64-17",
        "JRE (Eclipse Temurin) x64 17",
        Java,
        0xffae42
    ),
    app!(
        "temurin-jre-x64-21",
        "JRE (Eclipse Temurin) x64 21",
        Java,
        0xffc857
    ),
    // ── Diseño e imagen ────────────────────────────────────────────────
    app!("krita", "Krita", Imaging, 0xf472b6),
    app!("blender", "Blender", Imaging, 0xf5792a),
    app!("paintnet", "Paint.NET", Imaging, 0x38bdf8),
    app!("gimp", "GIMP", Imaging, 0xf59e0b),
    app!("irfanview", "IrfanView", Imaging, 0xef4444),
    app!("xnview", "XnView", Imaging, 0x22c55e),
    app!("inkscape", "Inkscape", Imaging, 0x6b7280),
    app!("faststone", "FastStone", Imaging, 0x0ea5e9),
    app!("greenshot", "Greenshot", Imaging, 0x22c55e),
    app!("sharex", "ShareX", Imaging, 0x3b82f6),
    app!("figma", "Figma", Imaging, 0xa259ff),
    app!("darktable", "darktable", Imaging, 0x6c7bff),
    app!("rawtherapee", "RawTherapee", Imaging, 0xffa640),
    app!("imageglass", "ImageGlass", Imaging, 0x29b6f6),
    app!("picpick", "PicPick", Imaging, 0xffc107),
    app!("lightshot", "Lightshot", Imaging, 0xff5a5a),
    app!("upscayl", "Upscayl", Imaging, 0xb388ff),
    // ── Seguridad ──────────────────────────────────────────────────────
    app!("malwarebytes", "Malwarebytes", Security, 0x2f8ef4),
    app!("avast", "Avast", Security, 0xff6b00),
    app!("avg", "AVG", Security, 0x22c55e),
    app!("spybot-2", "Spybot 2", Security, 0x16a34a),
    app!("avira", "Avira", Security, 0xef4444),
    app!("superantispyware", "SUPERAntiSpyware", Security, 0xf59e0b),
    app!("veracrypt", "VeraCrypt", Security, 0x00d9ff),
    app!("cryptomator", "Cryptomator", Security, 0x39ff88),
    app!("proton-vpn", "Proton VPN", Security, 0x8b5cf6),
    app!("nordvpn", "NordVPN", Security, 0x4d8dff),
    app!("mullvad-vpn", "Mullvad VPN", Security, 0xffd43b),
    app!("cloudflare-warp", "Cloudflare WARP", Security, 0xff8c1a),
    app!("adwcleaner", "AdwCleaner", Security, 0xffb347),
    app!("bitdefender", "Bitdefender", Security, 0xff3b3b),
    app!("kaspersky", "Kaspersky", Security, 0x3ddc84),
    app!("glasswire", "GlassWire", Security, 0x28c8ff),
    // ── Compresión ─────────────────────────────────────────────────────
    app!("7zip", "7-Zip", Compression, 0xeab308),
    app!("peazip", "PeaZip", Compression, 0x22c55e),
    app!("winrar", "WinRAR", Compression, 0x8b5cf6),
    app!("nanazip", "NanaZip", Compression, 0xff6ec7),
    app!("bandizip", "Bandizip", Compression, 0x4dc3ff),
    // ── Utilidades ─────────────────────────────────────────────────────
    app!("wireshark", "Wireshark", Utilities, 0x0ea5e9),
    app!("powertoys", "PowerToys", Utilities, 0x60a5fa),
    app!("anydesk", "AnyDesk", Utilities, 0xef4444),
    app!("teamviewer-15", "TeamViewer 15", Utilities, 0x3b82f6),
    app!("windows-app", "Windows App", Utilities, 0x22c55e),
    app!("imgburn", "ImgBurn", Utilities, 0xf59e0b),
    app!("tightvnc", "TightVNC", Utilities, 0x6366f1),
    app!("ultravnc", "UltraVNC", Utilities, 0x8b5cf6),
    app!("rustdesk", "RustDesk", Utilities, 0xf97316),
    app!("tailscale", "Tailscale", Utilities, 0x64748b),
    app!("wireguard", "WireGuard", Utilities, 0xdc2626),
    app!("zerotier-one", "ZeroTier One", Utilities, 0x6366f1),
    app!("teracopy", "TeraCopy", Utilities, 0x0ea5e9),
    app!("cdburnerxp", "CDBurnerXP", Utilities, 0x6366f1),
    app!("revo", "Revo", Utilities, 0xf97316),
    app!("launchy", "Launchy", Utilities, 0xf43f5e),
    app!("windirstat", "WinDirStat", Utilities, 0x22c55e),
    app!("treesize-free", "TreeSize Free", Utilities, 0x10b981),
    app!("wiztree", "WizTree", Utilities, 0x16a34a),
    app!(
        "advanced-ip-scanner",
        "Advanced IP Scanner",
        Utilities,
        0x3b82f6
    ),
    app!("glary", "Glary", Utilities, 0x38bdf8),
    app!("infrarecorder", "InfraRecorder", Utilities, 0xf59e0b),
    app!("open-shell", "Open-Shell", Utilities, 0x0ea5e9),
    app!("ccleaner", "CCleaner", Utilities, 0xef4444),
    app!("virtualbox", "Oracle VirtualBox", Utilities, 0x3b82f6),
    app!("parsec", "Parsec", Utilities, 0xa855f7),
    app!("balenaetcher", "balenaEtcher", Utilities, 0x3b82f6),
    app!("rufus", "Rufus", Utilities, 0x00d0ff),
    app!("ventoy", "Ventoy", Utilities, 0x00e0a4),
    app!("lively-wallpaper", "Lively Wallpaper", Utilities, 0x9b6bff),
    app!("flux", "f.lux", Utilities, 0xffa53d),
    app!("eartrumpet", "EarTrumpet", Utilities, 0x2ee6c8),
    app!("autohotkey", "AutoHotkey", Utilities, 0xffb300),
    app!("translucenttb", "TranslucentTB", Utilities, 0x2ee6c8),
    app!("flow-launcher", "Flow Launcher", Utilities, 0x4dd0ff),
    app!("moonlight", "Moonlight", Utilities, 0x7c9cff),
    app!("sunshine", "Sunshine", Utilities, 0xffc247),
    // ── Hardware y diagnóstico ─────────────────────────────────────────
    app!("cpu-z", "CPU-Z", Hardware, 0x6366f1),
    app!("gpu-z", "GPU-Z", Hardware, 0x39d98a),
    app!("hwinfo", "HWiNFO", Hardware, 0x2ee6c8),
    app!("hwmonitor", "HWMonitor", Hardware, 0xff7a45),
    app!("crystaldiskinfo", "CrystalDiskInfo", Hardware, 0x6cd4ff),
    app!("crystaldiskmark", "CrystalDiskMark", Hardware, 0x4dd0ff),
    app!("msi-afterburner", "MSI Afterburner", Hardware, 0xff4d4d),
    app!("occt", "OCCT", Hardware, 0xff5252),
    // ── Inteligencia artificial ────────────────────────────────────────
    app!("chatgpt", "ChatGPT", Ai, 0x10a37f),
    app!("claude", "Claude", Ai, 0xd97757),
    app!("microsoft-copilot", "Microsoft Copilot", Ai, 0x6366f1),
    app!("perplexity", "Perplexity", Ai, 0x20c4d6),
    app!("ollama", "Ollama", Ai, 0xcfd8ff),
    app!("lm-studio", "LM Studio", Ai, 0x7c6bff),
    app!("jan", "Jan", Ai, 0x8b5cf6),
    app!("gpt4all", "GPT4All", Ai, 0x00e0c6),
    // ── Juegos ─────────────────────────────────────────────────────────
    app!("steam", "Steam", Gaming, 0x66c0f4),
    app!("epic-games", "Epic Games Launcher", Gaming, 0x94a3b8),
    app!("gog-galaxy", "GOG Galaxy", Gaming, 0x9b6bff),
    app!("ea-app", "EA app", Gaming, 0xff5a1f),
    app!("ubisoft-connect", "Ubisoft Connect", Gaming, 0x4aa8ff),
    app!("battle-net", "Battle.net", Gaming, 0x2e9bff),
    app!("itch-io", "itch.io", Gaming, 0xfa5c5c),
    app!("playnite", "Playnite", Gaming, 0xb388ff),
    app!("prism-launcher", "Prism Launcher", Gaming, 0xb06bff),
    // ── Productividad ──────────────────────────────────────────────────
    app!("evernote", "Evernote", Productivity, 0x2dbe60),
    app!("grammarly", "Grammarly", Productivity, 0x15c39a),
    app!("notion", "Notion", Productivity, 0xc8c8e0),
    app!("obsidian", "Obsidian", Productivity, 0xa78bfa),
    app!("todoist", "Todoist", Productivity, 0xff4d4d),
    app!("anki", "Anki", Productivity, 0x5aa9ff),
    app!(
        "microsoft-365",
        "Microsoft 365 (Office)",
        Productivity,
        0xff7a45
    ),
    app!("xmind", "Xmind", Productivity, 0xff4d6d),
    // ── Otros ──────────────────────────────────────────────────────────
    app!("google-earth", "Google Earth", Other, 0x4285f4),
    app!("keepass-2", "KeePass 2", Other, 0x38bdf8),
    app!("keepassxc", "KeePassXC", Other, 0x22c55e),
    app!("1password", "1Password", Other, 0x0364d3),
    app!("bitwarden", "Bitwarden", Other, 0x3b82f6),
    app!("everything", "Everything", Other, 0xf59e0b),
    app!("nv-access", "NV Access", Other, 0x8b5cf6),
    app!("geogebra-classic", "GeoGebra Classic", Other, 0x8b5cf6),
    // ── Impresión 3D ───────────────────────────────────────────────────
    app!("bambu-studio", "Bambu Studio", Printing3D, 0x22c55e),
    app!("ultimaker-cura", "UltiMaker Cura", Printing3D, 0x0ea5e9),
    app!("freecad", "FreeCAD", Printing3D, 0xef4444),
    app!("prusaslicer", "PrusaSlicer", Printing3D, 0xf97316),
    app!("orcaslicer", "OrcaSlicer", Printing3D, 0x2ee6c8),
    app!("openscad", "OpenSCAD", Printing3D, 0xf5e642),
    // ── Compartir archivos ─────────────────────────────────────────────
    app!("qbittorrent", "qBittorrent", FileSharing, 0x2f67b2),
    app!("deluge", "Deluge", FileSharing, 0x3ea6ff),
    app!("transmission", "Transmission", FileSharing, 0xff5c4d),
    app!("nicotine-plus", "Nicotine+", FileSharing, 0xffe94d),
    app!(
        "free-download-manager",
        "Free Download Manager",
        FileSharing,
        0x00b4d8
    ),
    app!("jdownloader", "JDownloader", FileSharing, 0x00c2ff),
    app!("motrix", "Motrix", FileSharing, 0x8b5cf6),
];

/// Cuántos programas hay en una categoría (sin contar `All`).
pub fn count_in(category: Category) -> usize {
    SOFTWARE
        .iter()
        .filter(|app| category == Category::All || app.category == category)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_are_unique_and_valid() {
        let mut ids = HashSet::new();
        for app in SOFTWARE {
            assert!(ids.insert(app.id), "id duplicado: {}", app.id);
            assert_ne!(
                app.category,
                Category::All,
                "{} usa la categoría All",
                app.id
            );
        }
        for id in INITIAL_SELECTION {
            assert!(
                SOFTWARE.iter().any(|app| app.id == *id),
                "la selección inicial referencia un id inexistente: {id}"
            );
        }
    }

    #[test]
    fn catalog_has_all_the_mock_apps() {
        // 324 programas: los 189 de la lista de referencia + 135 añadidos.
        assert_eq!(SOFTWARE.len(), 324);
        assert_eq!(count_in(Category::All), 324);

        let expected = [
            (Category::WebBrowsers, 12),
            (Category::Messaging, 16),
            (Category::Media, 27),
            (Category::Documents, 15),
            (Category::OnlineStorage, 10),
            (Category::DeveloperTools, 45),
            (Category::DotNet, 27),
            (Category::VcRedist, 16),
            (Category::Java, 27),
            (Category::Imaging, 17),
            (Category::Security, 16),
            (Category::Compression, 5),
            (Category::Utilities, 37),
            (Category::Hardware, 8),
            (Category::Ai, 8),
            (Category::Gaming, 9),
            (Category::Productivity, 8),
            (Category::Other, 8),
            (Category::Printing3D, 6),
            (Category::FileSharing, 7),
        ];
        let mut sum = 0;
        for (category, count) in expected {
            assert_eq!(count_in(category), count, "conteo de {:?}", category);
            sum += count;
        }
        assert_eq!(sum, SOFTWARE.len());
    }
}
