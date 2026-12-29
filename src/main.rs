//! Circe — instalador de programas esenciales (UI cyberpunk con GPUI).
//!
//! Flujo real con winget (Windows Package Manager):
//! 1. Catálogo (`catalog.rs`, 324 apps mock; 302 con paquete real en winget).
//! 2. Revisión: antes de instalar se consulta en winget la versión disponible
//!    (y si ya está instalada) para que el usuario vea qué se va a descargar.
//! 3. Instalación real: se ejecuta `winget install --id <id> --exact --silent`
//!    por cada app, con posibilidad de cancelar.

mod catalog;
mod fallback;
mod icons;
mod theme;
mod winget;

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::io::{BufRead, BufReader, Read};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::pin::Pin;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::task::{Context as TaskContext, Poll, Waker};
use std::time::{Duration, Instant};

use catalog::{Category, INITIAL_SELECTION, SOFTWARE, Software};
use fallback::{Fallback, fallback};
use gpui::{
    App, AppContext, Bounds, ClickEvent, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, Keystroke, ParentElement, QuitMode, Render,
    Rgba, SharedString, StatefulInteractiveElement, Styled, Task, TaskExt, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, img, linear_color_stop, linear_gradient,
    prelude::FluentBuilder, px, relative, size,
};
use gpui_platform::application;
use icons::{CirceAssets, icon_png};
use theme::*;

/// Ancho de la barra lateral de categorías.
const SIDEBAR_W: f32 = 236.0;
/// Margen horizontal del área principal.
const CONTENT_PAD: f32 = 24.0;
/// Separación entre tarjetas de la rejilla.
const CARD_GAP: f32 = 10.0;
/// Ancho mínimo de una tarjeta; decide cuántas columnas caben.
const MIN_CARD_W: f32 = 268.0;
/// Largo máximo del texto de búsqueda.
const MAX_QUERY_CHARS: usize = 48;
/// Evita que se abra una ventana de consola al lanzar winget/taskkill.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Consultas de versión simultáneas antes de instalar.
const REVIEW_CONCURRENCY: usize = 4;
/// Reintentos y espera cuando Windows Installer está ocupado (código 1618).
const MSI_BUSY_RETRIES: u32 = 2;
const MSI_BUSY_WAIT_SECS: u64 = 6;
/// Mensaje amigable cuando Windows Installer está ocupado con otra instalación.
const MSG_MSI_BUSY: &str = "Otra instalación está en curso (código 1618, Windows Installer ocupado). Cierra el instalador o el aviso de permisos de Windows y reintenta; si sigue igual, reinicia el equipo.";

/// Tipografía principal de la interfaz (nombres, subtítulos).
const SANS: &str = "Segoe UI";
/// Tipografía monoespaciada para etiquetas, contadores y detalles "terminal".
const MONO: &str = "Consolas";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Catalog,
    /// Consultando en winget qué versión se descargaría de cada app.
    Review,
    /// Instalación real en curso.
    Installing,
    /// Proceso terminado (con o sin errores).
    Finished,
}

/// Estado de la revisión de una app antes de instalar.
#[derive(Clone, PartialEq)]
enum ReviewStatus {
    Pending,
    Checking,
    /// No está instalada: se descargaría esta versión.
    Ready {
        version: String,
    },
    /// Instalada con otra versión: se actualizaría a `to`.
    Update {
        from: String,
        to: String,
    },
    /// Ya instalada y en la última versión: no hay nada que hacer.
    Installed {
        version: String,
    },
    /// Sin paquete en winget: Plan B, se abre la página oficial de descarga.
    Web,
    /// No se puede instalar con winget (sin paquete o error de consulta).
    Unavailable {
        reason: String,
    },
}

/// De dónde se obtiene una app: origen `winget`, Microsoft Store (Plan B) o
/// página oficial de descarga (Plan B manual, se abre en el navegador).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Winget(&'static str),
    Store(&'static str),
    Web(&'static str),
}

impl Source {
    fn for_app(app_id: &str) -> Option<Self> {
        if let Some(id) = winget::winget_id(app_id) {
            return Some(Source::Winget(id));
        }
        match fallback(app_id)? {
            Fallback::Store(id) => Some(Source::Store(id)),
            Fallback::Web(url) => Some(Source::Web(url)),
        }
    }

    /// Texto que identifica la fuente bajo el nombre en la revisión.
    fn label(self) -> String {
        match self {
            Source::Winget(id) => id.to_string(),
            Source::Store(id) => format!("Microsoft Store · {}", id),
            Source::Web(_) => "Plan B · web oficial".to_string(),
        }
    }
}

/// Estado de una app durante/después de la instalación real.
#[derive(Clone, Copy, PartialEq, Eq)]
enum InstallStatus {
    Queued,
    /// winget está descargando e instalando la app.
    Downloading,
    Done,
    Failed,
    /// No se intentó instalar (ya instalada o no disponible en winget).
    Skipped,
}

#[derive(Clone)]
struct InstallItem {
    id: &'static str,
    name: &'static str,
    color: u32,
    /// De dónde se instala la app (`None` si no hay fuente ni Plan B).
    source: Option<Source>,
    review: ReviewStatus,
    status: InstallStatus,
    /// Nota (éxito con matiz) o mensaje de error de winget.
    message: Option<String>,
}

impl InstallItem {
    fn version(&self) -> Option<&str> {
        match &self.review {
            ReviewStatus::Ready { version } if !version.is_empty() => Some(version),
            ReviewStatus::Ready { .. } => None,
            ReviewStatus::Update { to, .. } => Some(to),
            ReviewStatus::Installed { version } => Some(version),
            _ => None,
        }
    }

    fn installable(&self) -> bool {
        matches!(
            self.review,
            ReviewStatus::Ready { .. } | ReviewStatus::Update { .. }
        )
    }

    fn reviewing(&self) -> bool {
        matches!(self.review, ReviewStatus::Pending | ReviewStatus::Checking)
    }
}

struct Circe {
    apps: Vec<Software>,
    selected: HashSet<&'static str>,
    filter: Category,
    /// Texto del buscador. Si no está vacío, la búsqueda es global (ignora la
    /// categoría seleccionada en la barra lateral).
    query: String,
    search_focus: FocusHandle,
    phase: Phase,
    install_items: Vec<InstallItem>,
    /// Fase 0..1 para animar las barras indeterminadas durante la instalación.
    pulse: f32,
    /// Tareas que consultan la versión de cada app en la fase de revisión.
    review_tasks: Vec<Task<()>>,
    /// Tarea de instalación real en curso.
    install_task: Option<Task<()>>,
    /// Tarea que anima `pulse` mientras se instala.
    pulse_task: Option<Task<()>>,
    /// PID del proceso winget en curso (para poder cancelar).
    current_pid: Arc<Mutex<Option<u32>>>,
    /// Apps detectadas como instaladas: id de la app → versión instalada.
    installed: HashMap<&'static str, String>,
    /// `true` mientras se está comprobando en segundo plano qué apps hay instaladas.
    scanning: bool,
    /// Tarea que va aplicando los resultados del escaneo de instaladas.
    scan_task: Option<Task<()>>,
    /// `winget install` en curso: índice del item y su progreso compartido
    /// (lo lee `pulse_task` para enseñar la etapa actual en la fila).
    active_install: Arc<Mutex<Option<(usize, Arc<Mutex<WingetProgress>>)>>>,
}

/// Salida acumulada y última etapa legible de un `winget install` en curso.
#[derive(Default)]
struct WingetProgress {
    output: String,
    stage: Option<String>,
}

/// Estado compartido entre los hilos que consultan winget y la tarea de la UI
/// que va aplicando los resultados del escaneo de apps instaladas.
struct ScanShared {
    pending: Vec<(Vec<&'static str>, Option<String>)>,
    remaining: usize,
}

impl Circe {
    fn new(cx: &mut Context<Self>) -> Self {
        // Arrancamos con la caché en disco para que los badges salgan al
        // instante y luego se refresca en segundo plano con winget.
        let installed = load_installed_cache();
        // Las apps ya instaladas no se seleccionan: no cuentan ni se pueden
        // marcar/desmarcar.
        let mut selected: HashSet<&'static str> = INITIAL_SELECTION.iter().copied().collect();
        for id in installed.keys() {
            selected.remove(id);
        }
        let mut this = Self {
            apps: SOFTWARE.to_vec(),
            selected,
            filter: Category::All,
            query: String::new(),
            search_focus: cx.focus_handle(),
            phase: Phase::Catalog,
            install_items: Vec::new(),
            pulse: 0.0,
            review_tasks: Vec::new(),
            install_task: None,
            pulse_task: None,
            current_pid: Arc::new(Mutex::new(None)),
            installed,
            scanning: false,
            scan_task: None,
            active_install: Arc::new(Mutex::new(None)),
        };
        this.start_installed_scan(cx);
        this
    }

    /// Comprueba en segundo plano (6 hilos, solo lectura) qué apps del
    /// catálogo están instaladas según `winget list --id <id> --exact` (origen
    /// `winget` o `msstore` para el Plan B de Microsoft Store) y va
    /// actualizando el mapa `installed` por lotes.
    fn start_installed_scan(&mut self, cx: &mut Context<Self>) {
        // Agrupamos por (origen, id): varias apps del catálogo pueden compartir
        // el mismo paquete (p. ej. variantes de una misma familia).
        let mut groups: HashMap<(&'static str, &'static str), Vec<&'static str>> = HashMap::new();
        for app in &self.apps {
            match Source::for_app(app.id) {
                Some(Source::Winget(id)) => groups.entry(("winget", id)).or_default().push(app.id),
                Some(Source::Store(id)) => groups.entry(("msstore", id)).or_default().push(app.id),
                _ => {}
            }
        }
        let mut jobs: Vec<((&'static str, &'static str), Vec<&'static str>)> =
            groups.into_iter().collect();
        jobs.sort_by_key(|(key, _)| *key);
        if jobs.is_empty() {
            return;
        }
        self.scanning = true;

        let shared = Arc::new(Mutex::new(ScanShared {
            pending: Vec::new(),
            remaining: jobs.len(),
        }));
        let jobs = Arc::new(jobs);
        const WORKERS: usize = 6;
        for worker in 0..WORKERS {
            let shared = shared.clone();
            let jobs = jobs.clone();
            std::thread::spawn(move || {
                let mut index = worker;
                while index < jobs.len() {
                    let ((source, package_id), app_ids) = &jobs[index];
                    let version = installed_version(package_id, source);
                    {
                        let mut state = shared.lock().unwrap();
                        state.pending.push((app_ids.clone(), version));
                        state.remaining -= 1;
                    }
                    index += WORKERS;
                }
            });
        }

        self.scan_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                let (batch, finished) = {
                    let mut state = shared.lock().unwrap();
                    (std::mem::take(&mut state.pending), state.remaining == 0)
                };
                if !batch.is_empty() {
                    let updated = this.update(cx, |app, cx| {
                        for (app_ids, version) in batch {
                            for app_id in app_ids {
                                match &version {
                                    Some(found) => {
                                        app.installed.insert(app_id, found.clone());
                                        // Si estaba marcada, se desmarca: las
                                        // apps instaladas no se seleccionan.
                                        app.selected.remove(app_id);
                                    }
                                    None => {
                                        app.installed.remove(app_id);
                                    }
                                }
                            }
                        }
                        // Guardamos el avance por si la ventana se cierra antes de
                        // terminar el escaneo (la próxima vez arranca con esto).
                        save_installed_cache(&app.installed);
                        cx.notify();
                    });
                    if updated.is_err() {
                        return;
                    }
                }
                if finished {
                    this.update(cx, |app, cx| {
                        app.scanning = false;
                        cx.notify();
                    })
                    .ok();
                    break;
                }
            }
        }));
    }

    // ── Acciones del catálogo ──────────────────────────────────────────

    fn toggle(&mut self, id: &'static str, cx: &mut Context<Self>) {
        // Las apps ya instaladas están bloqueadas: no se marcan ni se cuentan.
        if self.installed.contains_key(id) {
            return;
        }
        if !self.selected.remove(id) {
            self.selected.insert(id);
        }
        cx.notify();
    }

    fn set_filter(&mut self, filter: Category, cx: &mut Context<Self>) {
        self.filter = filter;
        // Elegir una categoría sale del modo búsqueda.
        self.query.clear();
        cx.notify();
    }

    fn clear_selection(&mut self, cx: &mut Context<Self>) {
        self.selected.clear();
        cx.notify();
    }

    fn clear_query(&mut self, cx: &mut Context<Self>) {
        self.query.clear();
        cx.notify();
    }

    /// Procesa una tecla mientras el buscador tiene el foco.
    fn handle_search_key(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        match keystroke.key.as_str() {
            "backspace" => {
                self.query.pop();
            }
            "escape" => {
                self.query.clear();
            }
            "space" => {
                if self.query.chars().count() < MAX_QUERY_CHARS {
                    self.query.push(' ');
                }
            }
            _ => {
                if keystroke.modifiers.control
                    || keystroke.modifiers.alt
                    || keystroke.modifiers.platform
                {
                    return;
                }
                let Some(ch) = keystroke.key_char.as_deref() else {
                    return;
                };
                if ch.chars().any(|c| c.is_control())
                    || self.query.chars().count() >= MAX_QUERY_CHARS
                {
                    return;
                }
                self.query.push_str(ch);
            }
        }
        cx.notify();
    }

    /// Marca (o desmarca) todos los programas visibles con el filtro actual,
    /// saltándose los que ya están instalados (no son seleccionables).
    fn toggle_visible(&mut self, cx: &mut Context<Self>) {
        let selectable: Vec<&'static str> = self
            .visible_apps()
            .iter()
            .filter(|app| !self.installed.contains_key(app.id))
            .map(|app| app.id)
            .collect();
        if selectable.is_empty() {
            return;
        }
        let all_selected = selectable.iter().all(|id| self.selected.contains(id));
        for id in selectable {
            if all_selected {
                self.selected.remove(id);
            } else {
                self.selected.insert(id);
            }
        }
        cx.notify();
    }

    /// Programas que se muestran ahora mismo en la rejilla.
    fn visible_apps(&self) -> Vec<Software> {
        let query = normalize(&self.query);
        self.apps
            .iter()
            .copied()
            .filter(|app| {
                if query.is_empty() {
                    self.filter == Category::All || app.category == self.filter
                } else {
                    // Búsqueda global por nombre o categoría.
                    normalize(app.name).contains(&query)
                        || normalize(app.category.label()).contains(&query)
                }
            })
            .collect()
    }

    // ── Fase 1: revisión de versiones (solo consulta a winget) ─────────

    /// Prepara la lista de apps seleccionadas y consulta en winget, para cada
    /// una, la versión que se descargaría y si ya está instalada.
    fn start_review(&mut self, cx: &mut Context<Self>) {
        if matches!(self.phase, Phase::Review | Phase::Installing) || self.selected.is_empty() {
            return;
        }

        self.install_items = self
            .apps
            .iter()
            .filter(|app| self.selected.contains(app.id))
            .map(|app| {
                let source = Source::for_app(app.id);
                let review = match source {
                    Some(Source::Winget(_)) | Some(Source::Store(_)) => ReviewStatus::Pending,
                    Some(Source::Web(_)) => ReviewStatus::Web,
                    None => ReviewStatus::Unavailable {
                        reason: "Sin paquete en winget".to_string(),
                    },
                };
                InstallItem {
                    id: app.id,
                    name: app.name,
                    color: app.color,
                    source,
                    review,
                    status: InstallStatus::Queued,
                    message: None,
                }
            })
            .collect();
        self.phase = Phase::Review;
        self.pulse = 0.0;

        let pending: Vec<(usize, Source)> = self
            .install_items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| match item.source {
                Some(source @ (Source::Winget(_) | Source::Store(_))) => Some((index, source)),
                _ => None,
            })
            .collect();

        self.review_tasks.clear();
        for (order, (index, source)) in pending.into_iter().enumerate() {
            // Escalonamos el arranque para no lanzar más de REVIEW_CONCURRENCY
            // consultas a la vez.
            let delay_ms = (order / REVIEW_CONCURRENCY) as u64 * 250;
            let task = cx.spawn(async move |this, cx| {
                if delay_ms > 0 {
                    cx.background_executor()
                        .timer(Duration::from_millis(delay_ms))
                        .await;
                }
                if this
                    .update(cx, |app, cx| {
                        if let Some(item) = app.install_items.get_mut(index) {
                            item.review = ReviewStatus::Checking;
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }

                let resolved = run_blocking(move || resolve_package(source)).await;
                // Aprovechamos lo aprendido en la revisión para actualizar la
                // leyenda de "instalada" del catálogo.
                let installed_now: Option<Option<String>> = match &resolved {
                    ReviewStatus::Ready { .. } => Some(None),
                    ReviewStatus::Update { from, .. } => Some(Some(from.clone())),
                    ReviewStatus::Installed { version } => Some(Some(version.clone())),
                    _ => None,
                };

                this.update(cx, |app, cx| {
                    if let Some(item) = app.install_items.get_mut(index) {
                        if let Some(known) = installed_now {
                            match known {
                                Some(version) => {
                                    app.installed.insert(item.id, version);
                                    app.selected.remove(item.id);
                                }
                                None => {
                                    app.installed.remove(item.id);
                                }
                            }
                        }
                        item.review = resolved;
                    }
                    cx.notify();
                })
                .ok();
            });
            self.review_tasks.push(task);
        }
    }

    /// Acción principal de la revisión: instala lo que hay en winget o en
    /// Microsoft Store; si solo hay apps con Plan B web, abre sus páginas
    /// oficiales de descarga en el navegador.
    fn review_primary(&mut self, cx: &mut Context<Self>) {
        if self.phase != Phase::Review || !self.review_done() {
            return;
        }
        if self.installable_count() > 0 {
            self.start_install(cx);
        } else {
            self.open_web_links(cx);
        }
    }

    /// Abre en el navegador la página oficial de las apps con Plan B web.
    fn open_web_links(&mut self, cx: &mut Context<Self>) {
        for item in &self.install_items {
            if let (ReviewStatus::Web, Some(Source::Web(url))) = (&item.review, item.source) {
                cx.open_url(url);
            }
        }
    }

    // ── Fase 2: instalación real con winget / Microsoft Store ──────────

    fn start_install(&mut self, cx: &mut Context<Self>) {
        if self.phase != Phase::Review || !self.review_done() {
            return;
        }

        // Las apps no instalables (ya instaladas / no disponibles / Plan B web)
        // se omiten.
        for item in &mut self.install_items {
            item.message = None;
            item.status = if item.installable() {
                InstallStatus::Queued
            } else {
                InstallStatus::Skipped
            };
        }
        self.current_pid.lock().unwrap().take();
        self.review_tasks.clear();
        *self.active_install.lock().unwrap() = None;

        if self.installable_count() == 0 {
            self.phase = Phase::Finished;
            cx.notify();
            return;
        }

        self.phase = Phase::Installing;
        self.pulse = 0.0;
        self.start_pulse(cx);

        let queue: Vec<usize> = self
            .install_items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.installable())
            .map(|(index, _)| index)
            .collect();
        let pid_slot = self.current_pid.clone();

        self.install_task = Some(cx.spawn(async move |this, cx| {
            for index in queue {
                // Estado compartido con el hilo que ejecuta winget: iremos
                // leyendo su salida para enseñar la etapa actual en la fila.
                let progress = Arc::new(Mutex::new(WingetProgress::default()));
                let prepared = this.update(cx, |app, cx| {
                    let item = app.install_items.get_mut(index)?;
                    let source = item.source?;
                    if !matches!(source, Source::Winget(_) | Source::Store(_)) {
                        return None;
                    }
                    item.status = InstallStatus::Downloading;
                    item.message = None;
                    *app.active_install.lock().unwrap() = Some((index, progress.clone()));
                    cx.notify();
                    Some(source)
                });

                let Ok(Some(source)) = prepared else {
                    this.update(cx, |app, _| {
                        *app.active_install.lock().unwrap() = None;
                    })
                    .ok();
                    break;
                };

                let pid_slot = pid_slot.clone();
                let outcome =
                    run_blocking(move || winget_install(source, &pid_slot, &progress)).await;

                let updated = this.update(cx, |app, cx| {
                    *app.active_install.lock().unwrap() = None;
                    let mut installed_now: Option<(&'static str, String)> = None;
                    if let Some(item) = app.install_items.get_mut(index) {
                        match outcome {
                            InstallOutcome::Ok { note, version } => {
                                item.status = InstallStatus::Done;
                                item.message = note;
                                // Si la fuente nos dio la versión real instalada
                                // (Microsoft Store), la usamos también para la
                                // fila y el catálogo.
                                let final_version = match version {
                                    Some(found) if !found.is_empty() => {
                                        item.review = ReviewStatus::Ready {
                                            version: found.clone(),
                                        };
                                        Some(found)
                                    }
                                    _ => {
                                        item.version().filter(|v| !v.is_empty()).map(str::to_string)
                                    }
                                };
                                if let Some(found) = final_version {
                                    installed_now = Some((item.id, found));
                                }
                            }
                            InstallOutcome::Failed(message) => {
                                item.status = InstallStatus::Failed;
                                item.message = Some(message);
                            }
                        }
                    }
                    if let Some((id, version)) = installed_now {
                        app.installed.insert(id, version);
                        app.selected.remove(id);
                    }
                    cx.notify();
                });
                if updated.is_err() {
                    break;
                }
            }

            let snapshot = this
                .update(cx, |app, cx| {
                    if app.phase == Phase::Installing {
                        app.phase = Phase::Finished;
                    }
                    cx.notify();
                    app.installed.clone()
                })
                .ok();
            if let Some(map) = snapshot {
                persist_installed_async(map);
            }
        }));
    }

    /// Tarea ligera que anima las barras indeterminadas mientras se instala y
    /// traslada la etapa actual de winget (y el tiempo transcurrido) a la fila.
    fn start_pulse(&mut self, cx: &mut Context<Self>) {
        self.pulse_task = Some(cx.spawn(async move |this, cx| {
            let mut active_started: Option<(usize, Instant)> = None;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(60))
                    .await;
                let keep_going = this
                    .update(cx, |app, cx| {
                        if app.phase != Phase::Installing {
                            return false;
                        }
                        app.pulse = (app.pulse + 0.045) % 1.0;
                        let live = app.active_install.lock().unwrap().clone();
                        if let Some((index, progress)) = live {
                            if active_started.map(|(i, _)| i) != Some(index) {
                                active_started = Some((index, Instant::now()));
                            }
                            let elapsed = active_started
                                .map(|(_, started)| started.elapsed().as_secs())
                                .unwrap_or(0);
                            let stage = progress.lock().unwrap().stage.clone();
                            let text = format!(
                                "{} · {} s",
                                stage.unwrap_or_else(|| "Iniciando winget…".to_string()),
                                elapsed
                            );
                            if let Some(item) = app.install_items.get_mut(index) {
                                if item.status == InstallStatus::Downloading
                                    && item.message.as_deref() != Some(text.as_str())
                                {
                                    item.message = Some(text);
                                }
                            }
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        }));
    }

    /// Cancela la revisión o la instalación en curso y vuelve al catálogo.
    fn cancel_to_catalog(&mut self, cx: &mut Context<Self>) {
        self.review_tasks.clear();
        self.install_task = None;
        self.pulse_task = None;
        *self.active_install.lock().unwrap() = None;
        kill_current_pid(&self.current_pid);
        self.install_items.clear();
        self.phase = Phase::Catalog;
        self.pulse = 0.0;
        cx.notify();
    }

    // ── Contadores ─────────────────────────────────────────────────────

    fn review_done(&self) -> bool {
        self.install_items.iter().all(|item| !item.reviewing())
    }

    fn review_resolved(&self) -> usize {
        self.install_items
            .iter()
            .filter(|item| !item.reviewing())
            .count()
    }

    fn installable_count(&self) -> usize {
        self.install_items
            .iter()
            .filter(|item| item.installable())
            .count()
    }

    /// Apps instalables ya procesadas (con éxito o con error) por winget.
    fn install_processed(&self) -> usize {
        self.install_items
            .iter()
            .filter(|item| {
                item.installable()
                    && matches!(item.status, InstallStatus::Done | InstallStatus::Failed)
            })
            .count()
    }

    fn done_count(&self) -> usize {
        self.install_items
            .iter()
            .filter(|item| item.status == InstallStatus::Done)
            .count()
    }

    fn failed_count(&self) -> usize {
        self.install_items
            .iter()
            .filter(|item| item.status == InstallStatus::Failed)
            .count()
    }

    // ── Pantallas ──────────────────────────────────────────────────────

    fn catalog_screen(
        &self,
        window: &mut Window,
        entity: &Entity<Circe>,
    ) -> impl IntoElement + 'static {
        let focused = self.search_focus.is_focused(window);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(top_bar(search_box(
                &self.query,
                focused,
                self.search_focus.clone(),
                entity,
            )))
            .child(gradient_rule())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .child(self.sidebar(entity))
                    .child(self.catalog_main(window, entity)),
            )
    }

    /// Barra lateral: lista numerada de categorías.
    fn sidebar(&self, entity: &Entity<Circe>) -> impl IntoElement + 'static {
        let searching = !self.query.trim().is_empty();

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(SIDEBAR_W))
            .h_full()
            .bg(c(PANEL))
            .border_r_1()
            .border_color(c(BORDER))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .px(px(18.))
                    .pt(px(14.))
                    .pb(px(8.))
                    .child(label("//", MAGENTA, 10.0, FontWeight::BOLD))
                    .child(label("CATEGORÍAS", CYAN_DIM, 10.0, FontWeight::BOLD)),
            )
            .child(
                div()
                    .id("sidebar-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(px(8.))
                    .pb(px(8.))
                    .gap(px(2.))
                    .children(Category::ALL.iter().enumerate().map(|(index, &category)| {
                        sidebar_item(
                            index,
                            category,
                            !searching && self.filter == category,
                            entity.clone(),
                        )
                    })),
            )
            .child(
                div()
                    .px(px(18.))
                    .py(px(11.))
                    .border_t_1()
                    .border_color(c(BORDER))
                    .child(label(
                        format!("// {} paquetes · v3.0", self.apps.len()),
                        TEXT_MUTED,
                        9.0,
                        FontWeight::NORMAL,
                    )),
            )
    }

    /// Área principal del catálogo: título, contexto, rejilla y pie.
    fn catalog_main(
        &self,
        window: &mut Window,
        entity: &Entity<Circe>,
    ) -> impl IntoElement + 'static {
        let searching = !self.query.trim().is_empty();
        let visible = self.visible_apps();

        // Rejilla responsive: cuántas columnas caben en el ancho disponible.
        let content_w =
            (window.viewport_size().width.as_f32() - SIDEBAR_W - 2.0 * CONTENT_PAD).max(240.0);
        let cols =
            (((content_w + CARD_GAP) / (MIN_CARD_W + CARD_GAP)).floor() as usize).clamp(1, 5);

        let filter_index = Category::ALL
            .iter()
            .position(|&category| category == self.filter)
            .unwrap_or(0);
        let accent = if searching {
            CYAN
        } else {
            self.filter.accent()
        };

        let context_title = if searching {
            format!("RESULTADOS: «{}»", self.query.trim().to_uppercase())
        } else if self.filter == Category::All {
            "TODOS LOS PROGRAMAS".to_string()
        } else {
            self.filter.label().to_uppercase()
        };

        // Las apps ya instaladas no son seleccionables: no cuentan para
        // "Seleccionar todo".
        let selectable_visible: Vec<&Software> = visible
            .iter()
            .filter(|app| !self.installed.contains_key(app.id))
            .collect();
        let all_visible_selected = !selectable_visible.is_empty()
            && selectable_visible
                .iter()
                .all(|app| self.selected.contains(app.id));
        let (toggle_label, toggle_color) = if all_visible_selected {
            ("[ QUITAR_SELECCIÓN ]", YELLOW)
        } else {
            ("[ SELECCIONAR_TODO ]", CYAN)
        };
        let installed_count = self
            .apps
            .iter()
            .filter(|app| self.installed.contains_key(app.id))
            .count();

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(11.))
                    .px(px(CONTENT_PAD))
                    .pt(px(16.))
                    .pb(px(11.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.))
                            .child(glitch_text("ELIGE TUS PROGRAMAS", 22.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(label(">", MAGENTA, 11.0, FontWeight::BLACK))
                                    .child(
                                        div()
                                            .font_family(SANS)
                                            .text_size(px(12.5))
                                            .line_height(px(17.))
                                            .text_color(c(TEXT_DIM))
                                            .whitespace_nowrap()
                                            .truncate()
                                            .child(
                                                "Marca lo que necesites y Circe lo instalará con winget.",
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(label("//", MAGENTA, 11.5, FontWeight::BOLD))
                                    .when(!searching && self.filter != Category::All, |el| {
                                        el.child(label(
                                            format!("[{:02}]", filter_index),
                                            accent,
                                            10.5,
                                            FontWeight::BOLD,
                                        ))
                                    })
                                    .child(
                                        div()
                                            .min_w(px(0.))
                                            .font_family(MONO)
                                            .text_size(px(12.))
                                            .line_height(px(16.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(c(TEXT))
                                            .whitespace_nowrap()
                                            .truncate()
                                            .child(context_title),
                                    )
                                    .child(label(
                                        format!("[{}]", visible.len()),
                                        accent,
                                        10.5,
                                        FontWeight::BOLD,
                                    )),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(12.))
                                    .when(self.scanning && installed_count == 0, |el| {
                                        el.child(label(
                                            "DETECTANDO INSTALADAS…",
                                            TEXT_MUTED,
                                            9.0,
                                            FontWeight::NORMAL,
                                        ))
                                    })
                                    .when(installed_count > 0, |el| {
                                        el.child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(6.))
                                                .child(green_check(14.0))
                                                .child(label(
                                                    format!(
                                                        "{} {}",
                                                        installed_count,
                                                        plural(
                                                            installed_count,
                                                            "INSTALADA",
                                                            "INSTALADAS"
                                                        )
                                                    ),
                                                    GREEN,
                                                    9.5,
                                                    FontWeight::BOLD,
                                                )),
                                        )
                                    })
                                    .when(!selectable_visible.is_empty(), |el| {
                                        el.child(text_button(
                                            "toggle-visible",
                                            toggle_label,
                                            toggle_color,
                                            entity.clone(),
                                            |this, cx| this.toggle_visible(cx),
                                        ))
                                    }),
                            ),
                    ),
            )
            .child(gradient_rule())
            .child(
                // Rejilla de programas (con scroll si no cabe)
                div()
                    .id("catalog-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_y_scroll()
                    .px(px(CONTENT_PAD))
                    .pt(px(12.))
                    .pb(px(12.))
                    .when(visible.is_empty(), |el| {
                        el.child(empty_state(&self.query, entity))
                    })
                    .when(!visible.is_empty(), |el| {
                        el.child(
                            div()
                                .grid()
                                .grid_cols(cols as u16)
                                .gap(px(CARD_GAP))
                                .w_full()
                                .children(visible.iter().map(|app| {
                                    app_card(
                                        app,
                                        self.selected.contains(app.id),
                                        self.installed.get(app.id).map(String::as_str),
                                        entity.clone(),
                                    )
                                })),
                        )
                    }),
            )
            .child(self.footer_bar(entity))
    }

    /// Barra inferior del catálogo: resumen de selección y botones.
    fn footer_bar(&self, entity: &Entity<Circe>) -> impl IntoElement + 'static {
        let count = self.selected.len();

        let install_label = match count {
            0 => "INSTALAR »".to_string(),
            1 => "INSTALAR 1 PROGRAMA »".to_string(),
            n => format!("INSTALAR {} PROGRAMAS »", n),
        };

        div()
            .flex()
            .flex_col()
            .w_full()
            .bg(c(PANEL))
            .child(gradient_rule())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(16.))
                    .w_full()
                    .px(px(CONTENT_PAD))
                    .py(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(7.))
                                    .child(label(">>", MAGENTA, 12.0, FontWeight::BLACK))
                                    .when(count == 0, |el| {
                                        el.child(label(
                                            "SIN_SELECCIÓN",
                                            TEXT_MUTED,
                                            12.0,
                                            FontWeight::SEMIBOLD,
                                        ))
                                    })
                                    .when(count > 0, |el| {
                                        el.child(label(
                                            count.to_string(),
                                            CYAN,
                                            13.0,
                                            FontWeight::BLACK,
                                        ))
                                        .child(label(
                                            if count == 1 {
                                                "PROGRAMA SELECCIONADO"
                                            } else {
                                                "PROGRAMAS SELECCIONADOS"
                                            },
                                            TEXT,
                                            12.0,
                                            FontWeight::SEMIBOLD,
                                        ))
                                    }),
                            )
                            .child(label(
                                "// ✓ = ya instalada (según winget) · instalación real con winget · algunas apps piden permisos de administrador",
                                TEXT_MUTED,
                                9.5,
                                FontWeight::NORMAL,
                            )),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .when(count > 0, |el| {
                                el.child(ghost_button(
                                    "clear-selection",
                                    "[ LIMPIAR ]",
                                    CYAN,
                                    entity.clone(),
                                    |this, cx| this.clear_selection(cx),
                                ))
                            })
                            .child(primary_button(
                                "install-button",
                                install_label,
                                count > 0,
                                entity.clone(),
                                |this, cx| this.start_review(cx),
                            )),
                    ),
            )
    }

    /// Pantalla de revisión / instalación / resultado (ocupa toda la ventana).
    fn flow_screen(&self, entity: &Entity<Circe>) -> impl IntoElement + 'static {
        let (command, command_color) = match self.phase {
            Phase::Review => ("./instalar --revisar", CYAN_DIM),
            Phase::Installing => ("./instalar --en-curso", CYAN_DIM),
            _ => ("./instalar --completado", GREEN),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(top_bar(prompt_line(command, command_color)))
            .child(gradient_rule())
            .child(match self.phase {
                Phase::Review => self.review_view(entity).into_any_element(),
                _ => self.install_view(entity).into_any_element(),
            })
    }

    /// Fase de revisión: lista de apps con la versión que se descargaría.
    fn review_view(&self, entity: &Entity<Circe>) -> impl IntoElement + 'static {
        let total = self.install_items.len();
        let resolved = self.review_resolved();
        let done = self.review_done();
        let installable = self.installable_count();
        let updates = self
            .install_items
            .iter()
            .filter(|item| matches!(item.review, ReviewStatus::Update { .. }))
            .count();
        let fresh = installable.saturating_sub(updates);
        let installed = self
            .install_items
            .iter()
            .filter(|item| matches!(item.review, ReviewStatus::Installed { .. }))
            .count();
        let unavailable = self
            .install_items
            .iter()
            .filter(|item| matches!(item.review, ReviewStatus::Unavailable { .. }))
            .count();
        let web = self
            .install_items
            .iter()
            .filter(|item| matches!(item.review, ReviewStatus::Web))
            .count();
        let fraction = if total > 0 {
            resolved as f32 / total as f32
        } else {
            1.0
        };

        let (cta_label, cta_enabled) = if !done {
            (format!("CONSULTANDO… ({}/{})", resolved, total), false)
        } else if installable == 0 && web > 0 {
            (
                format!(
                    "ABRIR PLAN B ({} {}) »",
                    web,
                    if web == 1 { "WEB" } else { "WEBS" }
                ),
                true,
            )
        } else if installable == 0 {
            ("NADA QUE INSTALAR".to_string(), false)
        } else {
            (
                format!(
                    "INSTALAR {} {} »",
                    installable,
                    if installable == 1 {
                        "PROGRAMA"
                    } else {
                        "PROGRAMAS"
                    }
                ),
                true,
            )
        };

        let footer_title = if done {
            "REVISIÓN_COMPLETADA".to_string()
        } else {
            format!("REVISANDO VERSIONES… ({}/{})", resolved, total)
        };
        let footer_detail = if done {
            let base = format!(
                "// {} por instalar · {} {} · {} ya {} · {} {} · {} Plan B (web)",
                fresh,
                updates,
                plural(updates, "actualización", "actualizaciones"),
                installed,
                plural(installed, "instalada", "instaladas"),
                unavailable,
                plural(unavailable, "no disponible", "no disponibles"),
                web
            );
            if web > 0 {
                format!(
                    "{} · clic en una fila WEB para abrir su descarga oficial",
                    base
                )
            } else {
                base
            }
        } else {
            "// consultando en winget la versión que se descargaría de cada app".to_string()
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .px(px(CONTENT_PAD))
                    .pt(px(16.))
                    .pb(px(14.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(glitch_text("REVISANDO PAQUETES", 22.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(label(">", MAGENTA, 11.0, FontWeight::BLACK))
                                    .child(
                                        div()
                                            .font_family(SANS)
                                            .text_size(px(12.5))
                                            .line_height(px(17.))
                                            .text_color(c(TEXT_DIM))
                                            .child(
                                                "Estas son las versiones que se descargarían. Todavía no se ha instalado nada. Plan B: Microsoft Store o web oficial.",
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        // Tarjeta de progreso de la revisión
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .w_full()
                            .px(px(16.))
                            .py(px(14.))
                            .rounded(px(6.))
                            .bg(c(CARD))
                            .border_1()
                            .border_color(tint(CYAN, 0x88))
                            .when(done, |el| el.shadow(glow(CYAN, 0x22, 14.)))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(12.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(8.))
                                            .child(label(
                                                if done {
                                                    "REVISIÓN_COMPLETADA"
                                                } else {
                                                    "REVISIÓN_DE_PAQUETES"
                                                },
                                                CYAN,
                                                11.0,
                                                FontWeight::BOLD,
                                            ))
                                            .child(label(
                                                format!("[{}_PKGS]", total),
                                                TEXT_MUTED,
                                                10.0,
                                                FontWeight::MEDIUM,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(9.))
                                            .child(label(
                                                format!("{}/{}", resolved, total),
                                                TEXT_DIM,
                                                11.5,
                                                FontWeight::BOLD,
                                            ))
                                            .child(label(
                                                format!("{}%", (fraction * 100.0).round() as u32),
                                                MAGENTA,
                                                13.0,
                                                FontWeight::BLACK,
                                            )),
                                    ),
                            )
                            .child(progress_bar_gradient(fraction, 10.0, CYAN, MAGENTA)),
                    ),
            )
            .child(
                // Lista de apps con la versión a descargar
                div()
                    .id("install-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_y_scroll()
                    .px(px(CONTENT_PAD))
                    .pb(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .w_full()
                            .children(
                                self.install_items
                                    .iter()
                                    .map(|item| review_row(item, entity.clone())),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .bg(c(PANEL))
                    .child(gradient_rule())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(16.))
                            .w_full()
                            .px(px(CONTENT_PAD))
                            .py(px(12.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .min_w(px(0.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(7.))
                                            .child(label(">>", MAGENTA, 12.0, FontWeight::BLACK))
                                            .child(label(footer_title, TEXT, 12.0, FontWeight::SEMIBOLD)),
                                    )
                                    .child(label(footer_detail, TEXT_MUTED, 9.5, FontWeight::NORMAL)),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(ghost_button(
                                        "cancel-review",
                                        "[ VOLVER ]",
                                        CYAN,
                                        entity.clone(),
                                        |this, cx| this.cancel_to_catalog(cx),
                                    ))
                                    .child(primary_button(
                                        "install-button",
                                        cta_label,
                                        cta_enabled,
                                        entity.clone(),
                                        |this, cx| this.review_primary(cx),
                                    )),
                            ),
                    ),
            )
    }

    /// Fase de instalación real y resultado final.
    fn install_view(&self, entity: &Entity<Circe>) -> impl IntoElement + 'static {
        let finished = self.phase == Phase::Finished;
        let total = self.installable_count();
        let processed = self.install_processed();
        let done = self.done_count();
        let failed = self.failed_count();
        let has_failures = finished && failed > 0;
        let web = self
            .install_items
            .iter()
            .filter(|item| matches!(item.review, ReviewStatus::Web))
            .count();
        let pct = if total > 0 {
            (processed as f32 / total as f32 * 100.0).round() as u32
        } else {
            100
        };
        let fraction = if total > 0 {
            processed as f32 / total as f32
        } else {
            1.0
        };

        let subtitle = if finished {
            let base = if failed == 0 {
                if done == 1 {
                    "Se instaló 1 programa con winget.".to_string()
                } else {
                    format!("Se instalaron {} programas con winget.", done)
                }
            } else {
                format!(
                    "{} instalados · {} con error · revisa el detalle en cada fila.",
                    done, failed
                )
            };
            if web > 0 {
                format!(
                    "{} {} en Plan B: clic en la fila WEB para abrir su descarga oficial.",
                    base, web
                )
            } else {
                base
            }
        } else {
            "Descargando e instalando con winget (Windows Package Manager). Si Windows pide permisos de administrador, acepta el aviso. No cierres la ventana."
                .to_string()
        };

        let (bar_from, bar_to, card_accent) = if finished {
            if has_failures {
                (RED, 0xff9a8a, RED)
            } else {
                (GREEN, 0x9dffb0, GREEN)
            }
        } else {
            (CYAN, MAGENTA, CYAN)
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .px(px(CONTENT_PAD))
                    .pt(px(16.))
                    .pb(px(14.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(14.))
                            .when(finished, |el| {
                                el.child(finished_badge(
                                    if has_failures { RED } else { GREEN },
                                    if has_failures { "!" } else { "✓" },
                                ))
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
                                    .child(if finished {
                                        if has_failures {
                                            glitch_text("REVISA LOS ERRORES", 22.0)
                                        } else {
                                            glitch_text("¡TODO LISTO!", 24.0)
                                        }
                                    } else {
                                        glitch_text("INSTALANDO TUS PROGRAMAS", 22.0)
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(label(">", MAGENTA, 11.0, FontWeight::BLACK))
                                            .child(
                                                div()
                                                    .font_family(SANS)
                                                    .text_size(px(12.5))
                                                    .line_height(px(17.))
                                                    .text_color(c(TEXT_DIM))
                                                    .child(subtitle),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        // Tarjeta de progreso general
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .w_full()
                            .px(px(16.))
                            .py(px(14.))
                            .rounded(px(6.))
                            .bg(c(CARD))
                            .border_1()
                            .border_color(tint(card_accent, 0x99))
                            .when(finished, |el| el.shadow(glow(card_accent, 0x33, 16.)))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(12.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(8.))
                                            .child(label(
                                                if finished {
                                                    if has_failures {
                                                        "INSTALACIÓN_TERMINADA"
                                                    } else {
                                                        "INSTALACIÓN_COMPLETADA"
                                                    }
                                                } else {
                                                    "PROGRESO_GENERAL"
                                                },
                                                card_accent,
                                                11.0,
                                                FontWeight::BOLD,
                                            ))
                                            .child(label(
                                                format!("[{}_PKGS]", total),
                                                TEXT_MUTED,
                                                10.0,
                                                FontWeight::MEDIUM,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(9.))
                                            .child(label(
                                                format!("{}/{}", processed, total),
                                                TEXT_DIM,
                                                11.5,
                                                FontWeight::BOLD,
                                            ))
                                            .child(label(
                                                format!("{}%", pct),
                                                if finished {
                                                    if has_failures { RED } else { GREEN }
                                                } else {
                                                    MAGENTA
                                                },
                                                13.0,
                                                FontWeight::BLACK,
                                            )),
                                    ),
                            )
                            .child(progress_bar_gradient(fraction, 10.0, bar_from, bar_to)),
                    ),
            )
            .child(
                // Lista de apps con su estado real
                div()
                    .id("install-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_y_scroll()
                    .px(px(CONTENT_PAD))
                    .pb(px(12.))
                    .child(
                        div().flex().flex_col().gap(px(8.)).w_full().children(
                            self.install_items
                                .iter()
                                .map(|item| install_row(item, self.pulse, entity.clone())),
                        ),
                    ),
            )
            .child(self.install_footer(entity, finished, done, failed))
    }

    fn install_footer(
        &self,
        entity: &Entity<Circe>,
        finished: bool,
        done: usize,
        failed: usize,
    ) -> impl IntoElement + 'static {
        let total = self.installable_count();
        let processed = self.install_processed();

        let footer_title = if finished {
            if failed == 0 {
                match done {
                    1 => "1 PROGRAMA INSTALADO [WINGET]".to_string(),
                    n => format!("{} PROGRAMAS INSTALADOS [WINGET]", n),
                }
            } else {
                format!("{} INSTALADOS · {} CON ERROR", done, failed)
            }
        } else {
            "INSTALACIÓN_EN_CURSO".to_string()
        };
        let footer_detail = if finished {
            let web = self
                .install_items
                .iter()
                .filter(|item| matches!(item.review, ReviewStatus::Web))
                .count();
            if web > 0 {
                "// resultados reales de winget · las filas WEB abren la descarga oficial con un clic"
                    .to_string()
            } else {
                "// resultados reales de winget · el detalle está en cada fila".to_string()
            }
        } else {
            format!(
                "// winget está instalando {}/{} · acepta el aviso de Windows si pide permisos · puedes cancelar en cualquier momento",
                processed, total
            )
        };

        div()
            .flex()
            .flex_col()
            .w_full()
            .bg(c(PANEL))
            .child(gradient_rule())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(16.))
                    .w_full()
                    .px(px(CONTENT_PAD))
                    .py(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(7.))
                                    .child(label(">>", MAGENTA, 12.0, FontWeight::BLACK))
                                    .child(label(footer_title, TEXT, 12.0, FontWeight::SEMIBOLD)),
                            )
                            .child(label(footer_detail, TEXT_MUTED, 9.5, FontWeight::NORMAL)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.))
                            .when(!finished, |el| {
                                el.child(ghost_button(
                                    "cancel-install",
                                    "[ CANCELAR ]",
                                    MAGENTA,
                                    entity.clone(),
                                    |this, cx| this.cancel_to_catalog(cx),
                                ))
                            })
                            .when(finished, |el| {
                                el.child(primary_button(
                                    "back-to-catalog",
                                    "VOLVER AL CATÁLOGO »",
                                    true,
                                    entity.clone(),
                                    |this, cx| this.cancel_to_catalog(cx),
                                ))
                            }),
                    ),
            )
    }
}

impl Render for Circe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let body = match self.phase {
            Phase::Catalog => self.catalog_screen(window, &entity).into_any_element(),
            Phase::Review | Phase::Installing | Phase::Finished => {
                self.flow_screen(&entity).into_any_element()
            }
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(linear_gradient(
                180.,
                linear_color_stop(c(BG_TOP), 0.0),
                linear_color_stop(c(BG), 1.0),
            ))
            .text_color(c(TEXT))
            .font_family(SANS)
            .child(body)
    }
}

// ── Ejecución de winget ────────────────────────────────────────────────

/// Resultado de intentar instalar una app con winget o Microsoft Store.
enum InstallOutcome {
    Ok {
        note: Option<String>,
        /// Versión realmente instalada (solo se consulta tras instalar desde Store).
        version: Option<String>,
    },
    Failed(String),
}

/// Ejecuta `f` en un hilo propio y devuelve un `Future` con su resultado.
/// Así las llamadas bloqueantes a winget no bloquean el hilo de la interfaz.
fn run_blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> impl Future<Output = T> + Send + 'static {
    struct Slot<T> {
        result: Mutex<Option<T>>,
        waker: Mutex<Option<Waker>>,
    }
    struct Fut<T> {
        slot: Arc<Slot<T>>,
    }
    impl<T> Future for Fut<T> {
        type Output = T;
        fn poll(self: Pin<&mut Self>, cx: &mut TaskContext<'_>) -> Poll<T> {
            if let Some(value) = self.slot.result.lock().unwrap().take() {
                return Poll::Ready(value);
            }
            *self.slot.waker.lock().unwrap() = Some(cx.waker().clone());
            // Volver a comprobar tras registrar el waker para evitar una carrera.
            if let Some(value) = self.slot.result.lock().unwrap().take() {
                return Poll::Ready(value);
            }
            Poll::Pending
        }
    }

    let slot = Arc::new(Slot {
        result: Mutex::new(None),
        waker: Mutex::new(None),
    });
    let thread_slot = slot.clone();
    std::thread::spawn(move || {
        let value = f();
        *thread_slot.result.lock().unwrap() = Some(value);
        if let Some(waker) = thread_slot.waker.lock().unwrap().take() {
            waker.wake();
        }
    });
    Fut { slot }
}

/// Construye un comando de winget sin ventana de consola y con salida en inglés.
fn winget_command(args: &[&str]) -> Command {
    let exe = std::env::var_os("LOCALAPPDATA")
        .map(|local| PathBuf::from(local).join("Microsoft/WindowsApps/winget.exe"))
        .filter(|path| path.exists());
    let mut cmd = match exe {
        Some(path) => Command::new(path),
        None => Command::new("winget"),
    };
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Consulta la versión a descargar y si la app ya está instalada. Es una
/// operación de solo lectura (no descarga ni instala nada). Según la fuente:
/// `winget show/list --source winget` o `--source msstore` (Plan B Store).
fn resolve_package(source: Source) -> ReviewStatus {
    match source {
        Source::Winget(winget_id) => resolve_winget(winget_id),
        Source::Store(store_id) => resolve_store(store_id),
        Source::Web(_) => ReviewStatus::Web,
    }
}

/// Consulta en winget la versión disponible de un paquete y si ya está
/// instalado.
fn resolve_winget(winget_id: &'static str) -> ReviewStatus {
    let show = winget_command(&[
        "show",
        "--id",
        winget_id,
        "--exact",
        "--source",
        "winget",
        "--disable-interactivity",
        "--accept-source-agreements",
        "--output-locale",
        "en-US",
    ])
    .output();

    let show = match show {
        Ok(output) => output,
        Err(err) => {
            return ReviewStatus::Unavailable {
                reason: format!("No se pudo ejecutar winget: {}", err),
            };
        }
    };
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&show.stdout),
        String::from_utf8_lossy(&show.stderr)
    );
    if !show.status.success() {
        let lower = text.to_lowercase();
        let reason = if lower.contains("no package found") {
            "No encontrado en winget".to_string()
        } else {
            format!("winget show falló ({})", exit_label(show.status.code()))
        };
        return ReviewStatus::Unavailable { reason };
    }
    let Some(version) = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("Version:"))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    else {
        return ReviewStatus::Unavailable {
            reason: "winget no devolvió versión".to_string(),
        };
    };

    match installed_version(winget_id, "winget") {
        Some(current) if current == version => ReviewStatus::Installed { version },
        Some(current) => ReviewStatus::Update {
            from: current,
            to: version,
        },
        None => ReviewStatus::Ready { version },
    }
}

/// Consulta en Microsoft Store (origen `msstore` de winget) si la app existe,
/// su versión y si ya está instalada. Para las apps con Plan B `Store`.
fn resolve_store(store_id: &'static str) -> ReviewStatus {
    let show = winget_command(&[
        "show",
        "--id",
        store_id,
        "--exact",
        "--source",
        "msstore",
        "--disable-interactivity",
        "--accept-source-agreements",
        "--output-locale",
        "en-US",
    ])
    .output();
    let show = match show {
        Ok(output) => output,
        Err(err) => {
            return ReviewStatus::Unavailable {
                reason: format!("No se pudo ejecutar winget: {}", err),
            };
        }
    };
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&show.stdout),
        String::from_utf8_lossy(&show.stderr)
    );
    if !show.status.success() {
        let lower = text.to_lowercase();
        let reason = if lower.contains("no package found") {
            "No encontrado en Microsoft Store".to_string()
        } else {
            format!(
                "Microsoft Store no respondió ({})",
                exit_label(show.status.code())
            )
        };
        return ReviewStatus::Unavailable { reason };
    }
    if let Some(installed) = installed_version(store_id, "msstore") {
        return ReviewStatus::Installed { version: installed };
    }
    let version = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("Version:"))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("unknown"))
        .unwrap_or_default();
    ReviewStatus::Ready { version }
}

/// Versión instalada según `winget list --id <id> --exact --source <source>`
/// (`"winget"` o `"msstore"`), si está instalada.
fn installed_version(package_id: &str, source: &str) -> Option<String> {
    let output = winget_command(&[
        "list",
        "--id",
        package_id,
        "--exact",
        "--source",
        source,
        "--disable-interactivity",
        "--accept-source-agreements",
        "--output-locale",
        "en-US",
    ])
    .output()
    .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let Some(pos) = line.find(package_id) else {
            continue;
        };
        let before = &line[..pos];
        let after = &line[pos + package_id.len()..];
        let boundary_before = before.is_empty() || before.ends_with(' ') || before.ends_with('\t');
        let boundary_after = after.is_empty() || after.starts_with(' ') || after.starts_with('\t');
        if boundary_before && boundary_after {
            if let Some(version) = after.split_whitespace().next() {
                return Some(version.to_string());
            }
        }
    }
    None
}

/// Deduce una etapa legible a partir de una línea de salida de `winget install`.
fn winget_stage(line: &str) -> Option<String> {
    let low = line.to_lowercase();
    if low.starts_with("found ") && low.contains(" version ") {
        return Some("Encontrado en winget · preparando descarga…".to_string());
    }
    if low.starts_with("downloading ") || low.starts_with("descargando ") {
        // «Downloading https://…/archivo.msi» → nombre del archivo
        let url = line.split_whitespace().nth(1).unwrap_or("");
        let file = url
            .split('?')
            .next()
            .unwrap_or("")
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .trim();
        return Some(if file.is_empty() || file.contains(':') {
            "Descargando instalador…".to_string()
        } else {
            format!("Descargando {}…", truncate_chars(file, 44))
        });
    }
    if low.contains("successfully verified installer hash")
        || low.contains("hash del instalador verificado")
    {
        return Some("Instalador verificado · iniciando instalación…".to_string());
    }
    if low.starts_with("starting package install") || low.starts_with("iniciando la instalación") {
        return Some("Instalando… si Windows pide permisos, acepta el aviso".to_string());
    }
    if low.starts_with("successfully installed") || low.starts_with("instalado correctamente") {
        return Some("Instalado · comprobando…".to_string());
    }
    if low.contains("no available upgrade found") || low.contains("no newer package versions") {
        return Some("Ya estaba instalada y actualizada".to_string());
    }
    None
}

/// Acumula la salida cruda de winget y actualiza la etapa legible.
fn winget_line(progress: &Arc<Mutex<WingetProgress>>, raw: &str) {
    let mut state = progress.lock().unwrap();
    state.output.push_str(raw);
    state.output.push('\n');
    for part in raw.split(['\r', '\n']) {
        let line = part.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(stage) = winget_stage(line) {
            state.stage = Some(stage);
        }
    }
}

/// Lee un flujo de salida de winget en un hilo y lo acumula en `progress`.
fn pump_winget<R: Read + Send + 'static>(
    stream: R,
    progress: Arc<Mutex<WingetProgress>>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&buf);
                    let text = text.trim_end_matches(['\r', '\n']);
                    winget_line(&progress, text);
                }
            }
        }
    })
}

/// Argumentos de `winget install` según la fuente: origen `winget`
/// (silencioso y con `--exact`) o Microsoft Store (`--source msstore`).
fn install_args(source: Source) -> Vec<&'static str> {
    match source {
        Source::Winget(id) => vec![
            "install",
            "--id",
            id,
            "--exact",
            "--source",
            "winget",
            "--silent",
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--disable-interactivity",
            "--output-locale",
            "en-US",
        ],
        Source::Store(id) => vec![
            "install",
            "--id",
            id,
            "--source",
            "msstore",
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--disable-interactivity",
            "--output-locale",
            "en-US",
        ],
        Source::Web(_) => Vec::new(),
    }
}

/// Instala (o actualiza) una app ejecutando winget (u origen `msstore`).
/// Registra el PID del proceso en `pid_slot` para que se pueda cancelar y va
/// volcando en `progress` la salida y la etapa actual (descarga,
/// verificación, instalación).
///
/// Si winget falla con el código 1618 (Windows Installer ocupado por otra
/// instalación en curso), espera unos segundos y lo reintenta antes de darse
/// por vencido: suele ser otra instalación (MSI) que acaba de terminar.
fn winget_install(
    source: Source,
    pid_slot: &Arc<Mutex<Option<u32>>>,
    progress: &Arc<Mutex<WingetProgress>>,
) -> InstallOutcome {
    let mut attempt = 0;
    loop {
        attempt += 1;
        let outcome = run_winget_install(source, pid_slot, progress);
        match outcome {
            InstallOutcome::Failed(message)
                if message == MSG_MSI_BUSY && attempt <= MSI_BUSY_RETRIES =>
            {
                for left in (1..=MSI_BUSY_WAIT_SECS).rev() {
                    progress.lock().unwrap().stage = Some(format!(
                        "Windows Installer ocupado (1618) · reintentando en {} s…",
                        left
                    ));
                    std::thread::sleep(Duration::from_secs(1));
                }
                let mut state = progress.lock().unwrap();
                state.output.clear();
                state.stage = Some("Reintentando instalación…".to_string());
            }
            other => return other,
        }
    }
}

/// Un intento de `winget install` para la fuente indicada.
fn run_winget_install(
    source: Source,
    pid_slot: &Arc<Mutex<Option<u32>>>,
    progress: &Arc<Mutex<WingetProgress>>,
) -> InstallOutcome {
    if matches!(source, Source::Web(_)) {
        return InstallOutcome::Failed(
            "Esta app no tiene instalador automático: ábrela desde su web oficial".to_string(),
        );
    }
    let args = install_args(source);
    let mut child = match winget_command(&args).spawn() {
        Ok(child) => child,
        Err(err) => return InstallOutcome::Failed(format!("No se pudo ejecutar winget: {}", err)),
    };
    *pid_slot.lock().unwrap() = Some(child.id());

    let out_thread = child
        .stdout
        .take()
        .map(|stdout| pump_winget(stdout, progress.clone()));
    let err_thread = child
        .stderr
        .take()
        .map(|stderr| pump_winget(stderr, progress.clone()));
    let status = child.wait();
    *pid_slot.lock().unwrap() = None;
    if let Some(handle) = out_thread {
        let _ = handle.join();
    }
    if let Some(handle) = err_thread {
        let _ = handle.join();
    }
    let status = match status {
        Ok(status) => status,
        Err(err) => return InstallOutcome::Failed(format!("Error esperando a winget: {}", err)),
    };
    let combined = progress.lock().unwrap().output.clone();
    let mut outcome = classify_install(status.success(), status.code(), &combined);
    // Tras instalar desde Microsoft Store, consultamos la versión real que
    // quedó instalada (a veces `winget show` no la conoce de antemano).
    if let (InstallOutcome::Ok { version, .. }, Source::Store(store_id)) = (&mut outcome, source) {
        if version.is_none() {
            for _ in 0..4 {
                if let Some(found) = installed_version(store_id, "msstore") {
                    *version = Some(found);
                    break;
                }
                std::thread::sleep(Duration::from_millis(800));
            }
        }
    }
    outcome
}

/// Interpreta la salida de `winget install`.
fn classify_install(success: bool, code: Option<i32>, combined: &str) -> InstallOutcome {
    let lower = combined.to_lowercase();

    if success {
        return InstallOutcome::Ok {
            note: None,
            version: None,
        };
    }
    if lower.contains("no newer package versions are available")
        || lower.contains("no available upgrade found")
    {
        return InstallOutcome::Ok {
            note: Some("Ya estaba instalada y actualizada".to_string()),
            version: None,
        };
    }
    if lower.contains("no package found matching input criteria")
        || lower.contains("no packages found matching input criteria")
    {
        return InstallOutcome::Failed("No se encontró el paquete en winget".to_string());
    }
    // Código 1618 = ERROR_INSTALL_ALREADY_RUNNING: otra instalación MSI en curso.
    if msi_busy(&lower) {
        return InstallOutcome::Failed(MSG_MSI_BUSY.to_string());
    }

    let error_line = combined.lines().map(str::trim).find(|line| {
        let low = line.to_lowercase();
        !line.is_empty()
            && (low.contains("error") || low.contains("failed") || low.contains("no se pudo"))
    });
    let last_line = combined
        .lines()
        .map(str::trim)
        .rev()
        .find(|line| !line.is_empty());
    let raw = error_line.or(last_line).unwrap_or("Error desconocido");
    let clean: String = raw
        .chars()
        .filter(|ch| !ch.is_control() && !matches!(ch, '█' | '▓' | '▒' | '░' | '■'))
        .collect();
    let clean = clean.trim();
    let message = if clean.is_empty() {
        format!("winget terminó con {}", exit_label(code))
    } else {
        format!("{} ({})", clean, exit_label(code))
    };
    InstallOutcome::Failed(truncate_chars(&message, 140))
}

/// Detecta en la salida de winget el error 1618 de Windows Installer
/// («otra instalación está en curso»).
fn msi_busy(lower: &str) -> bool {
    lower.contains("another installation is already in progress")
        || lower.contains("exit code: 1618")
        || lower.contains("exit code 1618")
        || lower.contains("installer failed: 1618")
        || lower.contains("0x80070652")
}

fn exit_label(code: Option<i32>) -> String {
    match code {
        Some(code) => format!("código {}", code),
        None => "código desconocido".to_string(),
    }
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// Ruta del caché de apps instaladas (`%LOCALAPPDATA%\Circe\installed.tsv`).
fn installed_cache_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|dir| PathBuf::from(dir).join("Circe").join("installed.tsv"))
}

/// Lee el caché de apps instaladas (id de app → versión). Si no existe,
/// devuelve un mapa vacío: el escaneo en segundo plano lo rellenará.
fn load_installed_cache() -> HashMap<&'static str, String> {
    let mut map = HashMap::new();
    let Some(path) = installed_cache_path() else {
        return map;
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return map;
    };
    for line in text.lines() {
        let mut parts = line.splitn(2, '\t');
        let (Some(id), Some(version)) = (parts.next(), parts.next()) else {
            continue;
        };
        let (id, version) = (id.trim(), version.trim());
        if version.is_empty() {
            continue;
        }
        if let Some(app) = SOFTWARE.iter().find(|app| app.id == id) {
            map.insert(app.id, version.to_string());
        }
    }
    map
}

/// Escribe el caché de apps instaladas en disco.
fn save_installed_cache(map: &HashMap<&'static str, String>) {
    let Some(path) = installed_cache_path() else {
        return;
    };
    let mut text = String::new();
    for app in SOFTWARE {
        if let Some(version) = map.get(app.id) {
            text.push_str(app.id);
            text.push('\t');
            text.push_str(version);
            text.push('\n');
        }
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, text);
}

/// Guarda el caché en un hilo aparte para no bloquear la UI.
fn persist_installed_async(map: HashMap<&'static str, String>) {
    std::thread::spawn(move || save_installed_cache(&map));
}

/// Mata el proceso de winget en curso (si lo hay) junto con sus hijos.
fn kill_current_pid(slot: &Arc<Mutex<Option<u32>>>) {
    let pid = slot.lock().unwrap().take();
    if let Some(pid) = pid {
        std::thread::spawn(move || {
            let mut cmd = Command::new("taskkill");
            cmd.args(["/PID", &pid.to_string(), "/T", "/F"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW);
            let _ = cmd.output();
        });
    }
}

// ── Componentes de UI ──────────────────────────────────────────────────

/// Elige singular o plural según la cantidad.
fn plural(n: usize, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 { one } else { many }
}

/// Minúsculas y sin acentos, para que «mensajeria» encuentre «Mensajería».
fn normalize(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .map(|ch| match ch {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// Iniciales para el icono de reserva: «Windows Terminal» → «WT».
fn monogram(name: &str) -> String {
    let mut words = name
        .split(|ch: char| ch.is_whitespace() || ch == '-' || ch == '/')
        .filter(|word| !word.is_empty());
    let first = words.next().unwrap_or("?");
    match words.next() {
        Some(second) => {
            let a = first.chars().next().unwrap_or('?');
            let b = second.chars().next().unwrap_or('?');
            format!("{}{}", a.to_uppercase(), b.to_uppercase())
        }
        None => first.chars().take(2).collect::<String>().to_uppercase(),
    }
}

/// Convierte una acción sobre `Circe` en un handler de clic de GPUI.
///
/// Se usa el handle `Entity<Circe>` (que es `'static`) en lugar de `&mut Context`
/// para que los componentes se puedan construir dentro de iteradores.
fn click_handler(
    entity: &Entity<Circe>,
    action: impl Fn(&mut Circe, &mut Context<Circe>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let entity = entity.clone();
    move |_, _, cx| {
        let _ = entity.update(cx, |this, cx| action(this, cx));
    }
}

/// Igual que [`click_handler`], pero la acción también recibe la ventana
/// (por ejemplo, para mover el foco al buscador).
fn click_handler_with_window(
    entity: &Entity<Circe>,
    action: impl Fn(&mut Circe, &mut Window, &mut Context<Circe>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let entity = entity.clone();
    move |_, window, cx| {
        let _ = entity.update(cx, |this, cx| action(this, window, cx));
    }
}

/// Texto monoespaciado con color, tamaño y peso.
fn label(
    text: impl Into<SharedString>,
    color: u32,
    size: f32,
    weight: FontWeight,
) -> impl IntoElement + 'static {
    div()
        .font_family(MONO)
        .text_size(px(size))
        .line_height(px(size + 4.0))
        .font_weight(weight)
        .text_color(c(color))
        .whitespace_nowrap()
        .child(text.into())
}

/// Línea horizontal de 1 px con degradado cian → magenta.
fn gradient_rule() -> impl IntoElement + 'static {
    div().w_full().h(px(1.)).bg(linear_gradient(
        90.,
        linear_color_stop(tint(CYAN, 0xc0), 0.0),
        linear_color_stop(tint(MAGENTA, 0xc0), 1.0),
    ))
}

/// Texto con aberración cromática (copias cian y magenta desplazadas).
fn glitch_text(text: &'static str, size: f32) -> impl IntoElement + 'static {
    let height = size * 1.2;
    // Consolas avanza ~0.55 em por carácter.
    let width = text.chars().count() as f32 * size * 0.55 + 10.0;
    let layer = |dx: f32, dy: f32, color: Rgba| {
        div()
            .absolute()
            .left(px(dx))
            .top(px(dy))
            .font_family(MONO)
            .font_weight(FontWeight::BLACK)
            .text_size(px(size))
            .line_height(px(height))
            .text_color(color)
            .whitespace_nowrap()
            .child(text)
    };

    div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .child(layer(1.6, 1.0, tint(MAGENTA, 0xd0)))
        .child(layer(-1.6, 0.0, tint(CYAN, 0xd0)))
        .child(layer(0.0, 0.0, c(TEXT)))
}

/// Logotipo cuadrado con la "C" de Circe y resplandor magenta.
fn brand_logo(size: f32) -> impl IntoElement + 'static {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(px(size))
        .h(px(size))
        .rounded(px(size * 0.2))
        .bg(tint(MAGENTA, 0x1f))
        .border_1()
        .border_color(c(MAGENTA))
        .shadow(glow(MAGENTA, 0x59, 12.))
        .font_family(MONO)
        .text_size(px(size * 0.58))
        .line_height(px(size * 0.66))
        .font_weight(FontWeight::BLACK)
        .text_color(c(MAGENTA_LIGHT))
        .child("C")
}

/// Chip verde que indica que la instalación es real (vía winget).
fn source_chip() -> impl IntoElement + 'static {
    div()
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(7.))
        .px(px(9.))
        .h(px(27.))
        .rounded(px(3.))
        .bg(tint(GREEN, 0x12))
        .border_1()
        .border_color(tint(GREEN, 0x80))
        .child(
            div()
                .flex_none()
                .w(px(6.))
                .h(px(6.))
                .rounded(px(1.))
                .bg(c(GREEN)),
        )
        .child(label("WINGET · REAL", GREEN, 9.5, FontWeight::BOLD))
}

/// Línea de terminal decorativa: `root@circe:~$ <comando>`.
fn prompt_line(command: &'static str, command_color: u32) -> impl IntoElement + 'static {
    div()
        .flex()
        .flex_row()
        .items_center()
        .child(label("root@circe", CYAN, 10.0, FontWeight::BOLD))
        .child(label(":", TEXT_MUTED, 10.0, FontWeight::NORMAL))
        .child(label("~", MAGENTA, 10.0, FontWeight::BOLD))
        .child(label("$ ", YELLOW, 10.0, FontWeight::BOLD))
        .child(label(command, command_color, 10.0, FontWeight::NORMAL))
}

/// Barra superior común a todas las pantallas: marca · centro · chip winget.
fn top_bar(center: impl IntoElement + 'static) -> impl IntoElement + 'static {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(16.))
        .w_full()
        .h(px(58.))
        .px(px(18.))
        .bg(c(PANEL))
        .child(
            div()
                .flex()
                .flex_none()
                .flex_row()
                .items_center()
                .gap(px(10.))
                .child(brand_logo(34.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .child(glitch_text("CIRCE", 18.0))
                        .child(label(
                            "INSTALADOR_ESENCIAL // v3.0",
                            TEXT_MUTED,
                            8.5,
                            FontWeight::MEDIUM,
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .justify_center()
                .min_w(px(0.))
                .child(center),
        )
        .child(source_chip())
}

/// Icono real de una app (PNG incrustado) o, si no tiene, un monograma de
/// reserva con su color de marca.
fn app_icon(
    app_id: &'static str,
    name: &'static str,
    color: u32,
    size: f32,
) -> impl IntoElement + 'static {
    let radius = size * 0.26;
    if icon_png(app_id).is_some() {
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .w(px(size))
            .h(px(size))
            .rounded(px(radius))
            .bg(tint(0xffffff, 0x0a))
            .border_1()
            .border_color(tint(0xffffff, 0x14))
            .child(img(format!("icons/{}.png", app_id)).size(px(size * 0.68)))
    } else {
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .w(px(size))
            .h(px(size))
            .rounded(px(radius))
            .bg(tint(color, 0x24))
            .border_1()
            .border_color(tint(color, 0x70))
            .font_family(MONO)
            .text_size(px(size * 0.33))
            .line_height(px(size * 0.4))
            .font_weight(FontWeight::BLACK)
            .text_color(c(color))
            .child(monogram(name))
    }
}

/// Elemento numerado de la barra lateral para una categoría.
fn sidebar_item(
    index: usize,
    category: Category,
    active: bool,
    entity: Entity<Circe>,
) -> impl IntoElement + 'static {
    let count = catalog::count_in(category);
    let accent = category.accent();

    div()
        .id(category.element_id())
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .h(px(30.))
        .rounded(px(3.))
        .when(active, |el| el.bg(tint(accent, 0x1e)))
        .when(!active, |el| el.hover(|style| style.bg(c(CARD))))
        .when(active, |el| {
            el.hover(move |style| style.bg(tint(accent, 0x2c)))
        })
        .cursor_pointer()
        .on_click(click_handler(&entity, move |this, cx| {
            this.set_filter(category, cx)
        }))
        .child(
            div()
                .flex_none()
                .w(px(3.))
                .h(px(30.))
                .when(active, |el| el.bg(c(accent))),
        )
        .child(
            div()
                .flex_none()
                .w(px(25.))
                .flex()
                .justify_center()
                .font_family(MONO)
                .text_size(px(9.0))
                .line_height(px(12.))
                .font_weight(FontWeight::BOLD)
                .text_color(if active { c(accent) } else { c(TEXT_MUTED) })
                .child(format!("{:02}", index)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .font_family(MONO)
                .text_size(px(10.5))
                .line_height(px(14.))
                .font_weight(if active {
                    FontWeight::BOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active { c(TEXT) } else { c(TEXT_DIM) })
                .whitespace_nowrap()
                .truncate()
                .child(category.label().to_uppercase()),
        )
        .child(
            div()
                .flex_none()
                .pr(px(8.))
                .font_family(MONO)
                .text_size(px(9.5))
                .line_height(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active { c(accent) } else { c(TEXT_MUTED) })
                .child(format!("{:03}", count)),
        )
}

/// Botón de texto tipo consola: `[ ACCIÓN ]`.
fn text_button(
    id: &'static str,
    label_text: impl Into<SharedString>,
    color: u32,
    entity: Entity<Circe>,
    action: impl Fn(&mut Circe, &mut Context<Circe>) + 'static,
) -> impl IntoElement + 'static {
    let label_text = label_text.into();
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .px(px(9.))
        .h(px(26.))
        .rounded(px(3.))
        .font_family(MONO)
        .text_size(px(10.0))
        .line_height(px(14.))
        .font_weight(FontWeight::BOLD)
        .text_color(c(color))
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |style| style.bg(tint(color, 0x1c)))
        .on_click(click_handler(&entity, action))
        .child(label_text)
}

/// Cursor de bloque del buscador (estilo terminal).
fn block_caret() -> impl IntoElement + 'static {
    div().flex_none().w(px(7.)).h(px(15.)).bg(tint(CYAN, 0xe6))
}

/// Caja de búsqueda tipo terminal. Se enfoca al hacer clic y filtra al escribir.
fn search_box(
    query: &str,
    focused: bool,
    focus: FocusHandle,
    entity: &Entity<Circe>,
) -> impl IntoElement + 'static {
    let has_query = !query.is_empty();

    let entity_keys = entity.clone();
    let on_key_down = move |event: &KeyDownEvent, _window: &mut Window, cx: &mut App| {
        let keystroke = event.keystroke.clone();
        let _ = entity_keys.update(cx, |this, cx| this.handle_search_key(&keystroke, cx));
    };

    let base = div()
        .id("search-box")
        .track_focus(&focus)
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(7.))
        .w(px(300.))
        .h(px(36.))
        .px(px(11.))
        .rounded(px(5.))
        .bg(c(0x080713))
        .border_1()
        .border_color(if focused { c(CYAN) } else { c(BORDER) })
        .when(focused, |el| el.shadow(glow(CYAN, 0x3d, 10.)))
        .when(!focused, |el| {
            el.hover(|style| style.border_color(c(CYAN_DIM)))
        })
        .cursor_text()
        .on_key_down(on_key_down)
        .on_click(click_handler_with_window(entity, |this, window, cx| {
            window.focus(&this.search_focus, cx);
            cx.notify();
        }))
        .child(label(">", MAGENTA, 12.5, FontWeight::BLACK));

    if has_query {
        base.child(
            div()
                .flex_none()
                .max_w(px(190.))
                .font_family(MONO)
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(c(TEXT))
                .whitespace_nowrap()
                .truncate()
                .child(query.to_string()),
        )
        .when(focused, |el| el.child(block_caret()))
        .child(div().flex_1().min_w(px(0.)))
        .child(
            div()
                .id("search-clear")
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .w(px(18.))
                .h(px(18.))
                .rounded(px(4.))
                .border_1()
                .border_color(c(BORDER_HOVER))
                .font_family(MONO)
                .text_size(px(11.))
                .line_height(px(12.))
                .text_color(c(TEXT_DIM))
                .cursor_pointer()
                .hover(|style| {
                    style
                        .bg(c(MAGENTA))
                        .border_color(c(MAGENTA))
                        .text_color(c(INK))
                })
                .on_click(click_handler(entity, |this, cx| this.clear_query(cx)))
                .child("×"),
        )
    } else {
        base.when(focused, |el| el.child(block_caret())).child(
            div()
                .flex_1()
                .min_w(px(0.))
                .font_family(MONO)
                .text_size(px(11.5))
                .line_height(px(17.))
                .text_color(c(TEXT_MUTED))
                .whitespace_nowrap()
                .truncate()
                .child("buscar programas…"),
        )
    }
}

/// Botón secundario: borde y texto de neón, sin relleno.
fn ghost_button(
    id: &'static str,
    label_text: impl Into<SharedString>,
    color: u32,
    entity: Entity<Circe>,
    on_click: impl Fn(&mut Circe, &mut Context<Circe>) + 'static,
) -> impl IntoElement + 'static {
    let label_text = label_text.into();
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .px(px(12.))
        .h(px(38.))
        .rounded(px(4.))
        .border_1()
        .border_color(tint(color, 0x88))
        .font_family(MONO)
        .text_size(px(11.0))
        .line_height(px(15.))
        .font_weight(FontWeight::BOLD)
        .text_color(c(color))
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |style| style.bg(tint(color, 0x1c)).border_color(c(color)))
        .on_click(click_handler(&entity, on_click))
        .child(label_text)
}

/// Botón principal: degradado magenta → naranja con resplandor. Si `enabled`
/// es false se ve deshabilitado y no responde al clic.
fn primary_button(
    id: &'static str,
    label_text: impl Into<SharedString>,
    enabled: bool,
    entity: Entity<Circe>,
    on_click: impl Fn(&mut Circe, &mut Context<Circe>) + 'static,
) -> impl IntoElement + 'static {
    let label_text = label_text.into();
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .px(px(16.))
        .h(px(38.))
        .rounded(px(4.))
        .border_1()
        .border_color(if enabled { c(MAGENTA) } else { c(BORDER) })
        .bg(if enabled { c(MAGENTA) } else { c(CARD) })
        .when(enabled, |el| {
            el.bg(linear_gradient(
                90.,
                linear_color_stop(c(MAGENTA), 0.0),
                linear_color_stop(c(0xff6a3d), 1.0),
            ))
            .shadow(glow(MAGENTA, 0x4d, 14.))
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(c(MAGENTA_LIGHT), 0.0),
                        linear_color_stop(c(0xff9a6b), 1.0),
                    ))
                    .shadow(glow(MAGENTA_LIGHT, 0x66, 18.))
            })
            .on_click(click_handler(&entity, on_click))
        })
        .font_family(MONO)
        .text_size(px(11.5))
        .line_height(px(15.))
        .font_weight(FontWeight::BLACK)
        .text_color(if enabled { c(INK) } else { c(TEXT_MUTED) })
        .whitespace_nowrap()
        .child(label_text)
}

/// Círculo verde con check (leyenda de "instalada").
fn green_check(size: f32) -> impl IntoElement + 'static {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(px(size))
        .h(px(size))
        .rounded_full()
        .bg(c(GREEN))
        .font_family(SANS)
        .text_size(px(size * 0.62))
        .line_height(px(size * 0.72))
        .font_weight(FontWeight::BOLD)
        .text_color(c(INK))
        .child("✓")
}

/// Tarjeta compacta y seleccionable de un programa dentro de la rejilla.
/// Si `installed` trae la versión instalada, la tarjeta muestra la insignia
/// verde y la leyenda «INSTALADA vX».
fn app_card(
    app: &Software,
    selected: bool,
    installed: Option<&str>,
    entity: Entity<Circe>,
) -> impl IntoElement + 'static {
    let app_id = app.id;
    let accent = app.category.accent();
    // Las apps ya instaladas quedan bloqueadas: no se marcan, no se cuentan
    // en la selección y no se pueden desmarcar.
    let locked = installed.is_some();
    let active_selected = selected && !locked;

    div()
        .id(app_id)
        .w_full()
        .h(px(58.))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.))
        .px(px(11.))
        .rounded(px(6.))
        .border_1()
        .border_color(if active_selected {
            c(MAGENTA)
        } else if locked {
            tint(GREEN, 0x55)
        } else {
            c(BORDER)
        })
        .bg(if active_selected {
            c(CARD_SELECTED)
        } else if locked {
            tint(GREEN, 0x0c)
        } else {
            c(CARD)
        })
        .when(active_selected, |el| el.shadow(glow(MAGENTA, 0x45, 12.)))
        .when(!locked, |el| {
            el.hover(move |style| {
                style
                    .bg(if active_selected {
                        c(CARD_SELECTED_HOVER)
                    } else {
                        c(CARD_HOVER)
                    })
                    .border_color(if active_selected {
                        c(MAGENTA_LIGHT)
                    } else {
                        c(BORDER_HOVER)
                    })
            })
            .cursor_pointer()
            .on_click(click_handler(&entity, move |this, cx| {
                this.toggle(app_id, cx);
            }))
        })
        .child(
            // Icono + insignia verde de "instalada" en la esquina
            div()
                .relative()
                .flex_none()
                .child(app_icon(app_id, app.name, app.color, 38.0))
                .when(installed.is_some(), |el| {
                    el.child(
                        div()
                            .absolute()
                            .left(px(25.))
                            .top(px(25.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(16.))
                            .h(px(16.))
                            .rounded_full()
                            .bg(c(GREEN))
                            .border_1()
                            .border_color(c(BG))
                            .font_family(SANS)
                            .text_size(px(9.))
                            .line_height(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(c(INK))
                            .child("✓"),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .flex_1()
                .min_w(px(0.))
                .child(
                    div()
                        .font_family(SANS)
                        .text_size(px(13.5))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(TEXT))
                        .whitespace_nowrap()
                        .truncate()
                        .child(app.name),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(5.))
                        .child(
                            div()
                                .flex_none()
                                .w(px(5.))
                                .h(px(5.))
                                .rounded(px(1.))
                                .bg(tint(accent, 0xe6)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .font_family(MONO)
                                .text_size(px(8.5))
                                .line_height(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(tint(accent, 0xe6))
                                .whitespace_nowrap()
                                .truncate()
                                .child(app.category.label().to_uppercase()),
                        )
                        .when_some(installed, |el, version| {
                            el.child(
                                div()
                                    .flex_none()
                                    .font_family(MONO)
                                    .text_size(px(8.0))
                                    .line_height(px(11.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(c(GREEN))
                                    .whitespace_nowrap()
                                    .child(format!("· INSTALADA v{}", version)),
                            )
                        }),
                ),
        )
        .child(
            // Checkbox: bloqueado en verde si ya está instalada; si no, normal
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .w(px(20.))
                .h(px(20.))
                .rounded(px(6.))
                .border_1()
                .border_color(if locked {
                    tint(GREEN, 0xb0)
                } else if active_selected {
                    c(MAGENTA)
                } else {
                    c(BORDER_HOVER)
                })
                .font_family(SANS)
                .text_size(px(13.))
                .line_height(px(15.))
                .font_weight(FontWeight::BOLD)
                .when(locked, |el| {
                    el.bg(tint(GREEN, 0x1c)).text_color(c(GREEN)).child("✓")
                })
                .when(active_selected, |el| {
                    el.bg(c(MAGENTA)).text_color(c(INK)).child("✓")
                }),
        )
}

/// Estado vacío cuando la búsqueda no encuentra nada.
fn empty_state(query: &str, entity: &Entity<Circe>) -> impl IntoElement + 'static {
    let trimmed = query.trim().to_string();
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(9.))
        .w_full()
        .py(px(64.))
        .child(label("// 404", MAGENTA, 28.0, FontWeight::BLACK))
        .child(label("SIN_RESULTADOS", TEXT, 15.0, FontWeight::BOLD))
        .child(
            div()
                .font_family(SANS)
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(c(TEXT_DIM))
                .child(format!("Ningún programa coincide con «{}»", trimmed)),
        )
        .child(div().h(px(6.)))
        .child(ghost_button(
            "clear-search",
            "[ LIMPIAR_BÚSQUEDA ]",
            CYAN,
            entity.clone(),
            |this, cx| this.clear_query(cx),
        ))
}

/// Fila de la fase de revisión: estado + versión que se descargaría.
/// Las filas del Plan B web son clicables y abren la página oficial de descarga.
fn review_row(item: &InstallItem, entity: Entity<Circe>) -> impl IntoElement + 'static {
    let (strip, state_text, state_color, right_text, right_color) = match &item.review {
        ReviewStatus::Pending => (
            BORDER_HOVER,
            "EN COLA".to_string(),
            TEXT_MUTED,
            "···".to_string(),
            TEXT_MUTED,
        ),
        ReviewStatus::Checking => (
            CYAN,
            "CONSULTANDO VERSIÓN…".to_string(),
            CYAN,
            "···".to_string(),
            CYAN_DIM,
        ),
        ReviewStatus::Ready { version } => (
            CYAN,
            match item.source {
                Some(Source::Store(_)) => "DESCARGAR E INSTALAR (MICROSOFT STORE)".to_string(),
                _ => "DESCARGAR E INSTALAR".to_string(),
            },
            CYAN,
            if version.is_empty() {
                "MICROSOFT STORE".to_string()
            } else {
                format!("v{}", version)
            },
            CYAN,
        ),
        ReviewStatus::Update { from, to } => (
            YELLOW,
            format!("ACTUALIZAR (desde v{})", from),
            YELLOW,
            format!("v{}", to),
            YELLOW,
        ),
        ReviewStatus::Installed { version } => (
            GREEN,
            "YA INSTALADA Y ACTUALIZADA".to_string(),
            GREEN,
            format!("v{}", version),
            GREEN,
        ),
        ReviewStatus::Web => (
            CYAN,
            "PLAN B · ABRIR PÁGINA OFICIAL DE DESCARGA »".to_string(),
            CYAN,
            "WEB".to_string(),
            CYAN,
        ),
        ReviewStatus::Unavailable { reason } => (RED, reason.clone(), RED, "—".to_string(), RED),
    };

    let (row_bg, row_border) = match &item.review {
        ReviewStatus::Unavailable { .. } => (tint(RED, 0x0d), tint(RED, 0x66)),
        ReviewStatus::Installed { .. } => (tint(GREEN, 0x0e), tint(GREEN, 0x66)),
        ReviewStatus::Web => (tint(CYAN, 0x0c), tint(CYAN, 0x66)),
        _ => (c(CARD), c(BORDER)),
    };
    let source_label = item
        .source
        .map(Source::label)
        .unwrap_or_else(|| "sin paquete en winget".to_string());
    let web_url = match (&item.review, item.source) {
        (ReviewStatus::Web, Some(Source::Web(url))) => Some(url),
        _ => None,
    };

    let mut row = div()
        .id(item.id)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.))
        .w_full()
        .h(px(60.))
        .pr(px(14.))
        .rounded(px(6.))
        .border_1()
        .border_color(row_border)
        .bg(row_bg)
        .child(div().flex_none().w(px(3.)).h(px(58.)).bg(c(strip)))
        .child(app_icon(item.id, item.name, item.color, 38.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .flex_1()
                .min_w(px(0.))
                .child(
                    div()
                        .font_family(SANS)
                        .text_size(px(14.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(TEXT))
                        .whitespace_nowrap()
                        .truncate()
                        .child(item.name),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex_none()
                                .max_w(px(230.))
                                .font_family(MONO)
                                .text_size(px(9.0))
                                .line_height(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c(TEXT_MUTED))
                                .whitespace_nowrap()
                                .truncate()
                                .child(source_label),
                        )
                        .child(label("·", TEXT_MUTED, 9.0, FontWeight::NORMAL))
                        .child(
                            div()
                                .min_w(px(0.))
                                .font_family(MONO)
                                .text_size(px(9.0))
                                .line_height(px(12.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(c(state_color))
                                .whitespace_nowrap()
                                .truncate()
                                .child(state_text),
                        ),
                ),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .justify_end()
                .font_family(MONO)
                .text_size(px(11.5))
                .line_height(px(15.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(right_color))
                .whitespace_nowrap()
                .child(right_text),
        );

    if let Some(url) = web_url {
        row = row
            .cursor_pointer()
            .hover(move |style| style.bg(tint(CYAN, 0x18)).border_color(c(CYAN)))
            .on_click(click_handler(&entity, move |_, cx| cx.open_url(url)));
    }
    row
}

/// Fila de la fase de instalación / resultado final. Las filas de apps con
/// Plan B web son clicables y abren su página oficial de descarga.
fn install_row(
    item: &InstallItem,
    pulse: f32,
    entity: Entity<Circe>,
) -> impl IntoElement + 'static {
    let version = item.version().unwrap_or("");
    let is_web = matches!(
        (&item.review, item.source),
        (ReviewStatus::Web, Some(Source::Web(_)))
    );
    let (status_text, status_color) = match item.status {
        InstallStatus::Queued => ("EN COLA".to_string(), TEXT_MUTED),
        InstallStatus::Downloading => (
            if version.is_empty() {
                "INSTALANDO…".to_string()
            } else {
                format!("DESCARGANDO v{}…", version)
            },
            CYAN,
        ),
        InstallStatus::Done => ("■ INSTALADO".to_string(), GREEN),
        InstallStatus::Failed => ("× ERROR".to_string(), RED),
        InstallStatus::Skipped if is_web => ("PLAN B · ABRIR WEB OFICIAL »".to_string(), CYAN),
        InstallStatus::Skipped => (
            match &item.review {
                ReviewStatus::Installed { .. } => "OMITIDA · YA INSTALADA".to_string(),
                _ => "OMITIDA · NO DISPONIBLE".to_string(),
            },
            TEXT_MUTED,
        ),
    };

    let (row_bg, row_border) = match item.status {
        InstallStatus::Done => (tint(GREEN, 0x12), tint(GREEN, 0x88)),
        InstallStatus::Failed => (tint(RED, 0x12), tint(RED, 0x88)),
        InstallStatus::Skipped if is_web => (tint(CYAN, 0x0c), tint(CYAN, 0x66)),
        _ => (c(CARD), c(BORDER)),
    };
    let highlight = item.status == InstallStatus::Done && item.message.is_none();

    let right_text = if is_web {
        "WEB »".to_string()
    } else if version.is_empty() {
        match item.status {
            InstallStatus::Skipped => "—".to_string(),
            InstallStatus::Downloading => "STORE".to_string(),
            _ => "···".to_string(),
        }
    } else {
        format!("v{}", version)
    };
    let right_color = match item.status {
        InstallStatus::Done => GREEN,
        InstallStatus::Failed => RED,
        InstallStatus::Skipped if is_web => CYAN,
        InstallStatus::Skipped => TEXT_MUTED,
        _ => TEXT,
    };

    // Segunda línea: barra de progreso o detalle (error / nota / omitida).
    let detail: Option<(String, u32)> = match item.status {
        InstallStatus::Failed => Some((
            item.message
                .clone()
                .unwrap_or_else(|| "winget devolvió un error".to_string()),
            RED,
        )),
        InstallStatus::Skipped => Some((
            match (&item.review, item.source) {
                (ReviewStatus::Installed { version }, _) => {
                    format!("Ya estaba instalada en la versión {}", version)
                }
                (ReviewStatus::Web, Some(Source::Web(_))) => {
                    "Sin paquete en winget: clic en esta fila para abrir la descarga oficial en tu navegador"
                        .to_string()
                }
                (ReviewStatus::Unavailable { reason }, _) => reason.clone(),
                _ => "Omitida".to_string(),
            },
            if is_web { CYAN } else { TEXT_MUTED },
        )),
        InstallStatus::Done => item.message.as_ref().map(|note| (note.clone(), GREEN)),
        InstallStatus::Downloading => Some((
            item.message
                .clone()
                .unwrap_or_else(|| "Iniciando winget…".to_string()),
            CYAN_DIM,
        )),
        _ => None,
    };

    let mut row = div()
        .id(item.id)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.))
        .w_full()
        .h(px(60.))
        .pr(px(14.))
        .rounded(px(6.))
        .border_1()
        .border_color(row_border)
        .bg(row_bg)
        .child(div().flex_none().w(px(3.)).h(px(58.)).bg(c(status_color)))
        .child(app_icon(item.id, item.name, item.color, 38.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .flex_1()
                .min_w(px(0.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .child(
                            div()
                                .font_family(SANS)
                                .text_size(px(14.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(TEXT))
                                .whitespace_nowrap()
                                .truncate()
                                .child(item.name),
                        )
                        .child(
                            div()
                                .flex_none()
                                .whitespace_nowrap()
                                .font_family(MONO)
                                .text_size(px(9.5))
                                .line_height(px(13.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(c(status_color))
                                .child(status_text),
                        ),
                )
                .child(match (&detail, item.status) {
                    // Mientras winget trabaja: etapa actual (descarga,
                    // verificación, instalación) + tiempo transcurrido, y la
                    // barra animada debajo.
                    (Some((text, _)), InstallStatus::Downloading) => div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .w_full()
                        .child(
                            div()
                                .font_family(MONO)
                                .text_size(px(9.5))
                                .line_height(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c(TEXT_DIM))
                                .whitespace_nowrap()
                                .truncate()
                                .child(text.clone()),
                        )
                        .child(progress_bar_gradient(pulse_fill(pulse), 5.0, CYAN, MAGENTA))
                        .into_any_element(),
                    (Some((text, color)), _) => div()
                        .font_family(MONO)
                        .text_size(px(9.0))
                        .line_height(px(12.))
                        .text_color(c(*color))
                        .whitespace_nowrap()
                        .truncate()
                        .child(text.clone())
                        .into_any_element(),
                    (None, InstallStatus::Downloading) => {
                        progress_bar_gradient(pulse_fill(pulse), 5.0, CYAN, MAGENTA)
                            .into_any_element()
                    }
                    (None, InstallStatus::Done) if highlight => {
                        progress_bar(1.0, 5.0, GREEN).into_any_element()
                    }
                    (None, _) => progress_bar(0.0, 5.0, status_color).into_any_element(),
                }),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .justify_end()
                .font_family(MONO)
                .text_size(px(12.0))
                .line_height(px(15.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(right_color))
                .whitespace_nowrap()
                .child(right_text),
        );

    let web_url = match (item.source, &item.review) {
        (Some(Source::Web(url)), ReviewStatus::Web) => Some(url),
        _ => None,
    };
    if let Some(url) = web_url {
        row = row
            .cursor_pointer()
            .hover(move |style| style.bg(tint(CYAN, 0x18)).border_color(c(CYAN)))
            .on_click(click_handler(&entity, move |_, cx| cx.open_url(url)));
    } else if item.status == InstallStatus::Done {
        row = row.shadow(glow(GREEN, 0x26, 12.));
    } else if item.status == InstallStatus::Failed {
        row = row.shadow(glow(RED, 0x26, 12.));
    }
    row
}

/// Fracción animada (0..1) de una barra indeterminada que va y viene.
fn pulse_fill(pulse: f32) -> f32 {
    let t = 1.0 - (2.0 * pulse - 1.0).abs();
    0.08 + 0.84 * t
}

/// Barra de progreso horizontal con relleno sólido.
fn progress_bar(value: f32, height: f32, color: u32) -> impl IntoElement + 'static {
    let value = value.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(height))
        .rounded(px(2.))
        .bg(c(TRACK))
        .overflow_hidden()
        .when(value > 0.0, |el| {
            el.child(div().h_full().w(relative(value)).bg(c(color)))
        })
}

/// Barra de progreso horizontal con relleno degradado.
fn progress_bar_gradient(
    value: f32,
    height: f32,
    from: u32,
    to: u32,
) -> impl IntoElement + 'static {
    let value = value.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(height))
        .rounded(px(2.))
        .bg(c(TRACK))
        .overflow_hidden()
        .when(value > 0.0, |el| {
            el.child(div().h_full().w(relative(value)).bg(linear_gradient(
                90.,
                linear_color_stop(c(from), 0.0),
                linear_color_stop(c(to), 1.0),
            )))
        })
}

/// Insignia cuadrada con check (o exclamación) para la pantalla final.
fn finished_badge(color: u32, glyph: &'static str) -> impl IntoElement + 'static {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(px(44.))
        .h(px(44.))
        .rounded(px(8.))
        .bg(tint(color, 0x1a))
        .border_1()
        .border_color(c(color))
        .shadow(glow(color, 0x55, 14.))
        .font_family(SANS)
        .text_size(px(22.))
        .line_height(px(26.))
        .font_weight(FontWeight::BOLD)
        .text_color(c(color))
        .child(glyph)
}

fn main() {
    application()
        .with_assets(CirceAssets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            // Tamaño inicial adaptado a la pantalla disponible.
            let (win_w, win_h) = match cx.primary_display() {
                Some(display) => {
                    let visible = display.visible_bounds().size;
                    (
                        (visible.width.as_f32() - 40.0).clamp(940.0, 1280.0),
                        (visible.height.as_f32() - 56.0).clamp(620.0, 820.0),
                    )
                }
                None => (1240.0, 820.0),
            };

            let bounds = Bounds::centered(None, size(px(win_w), px(win_h)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("CIRCE // Instalador de programas esenciales".into()),
                        ..Default::default()
                    }),
                    window_min_size: Some(size(px(940.0), px(620.0))),
                    app_id: Some("circe".to_string()),
                    ..Default::default()
                },
                |_, cx| cx.new(|cx| Circe::new(cx)),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detecta_windows_installer_ocupado() {
        let out = "Found Notepad++ [Notepad++.Notepad++] Version 8.9.9.1\n\
                   Successfully verified installer hash\n\
                   Starting package install...\n\
                   Installer failed with exit code: 1618\n";
        match classify_install(false, Some(-1978335189), out) {
            InstallOutcome::Failed(msg) => assert_eq!(msg, MSG_MSI_BUSY),
            InstallOutcome::Ok { .. } => panic!("esperaba Failed por código 1618"),
        }
        assert!(msi_busy("another installation is already in progress"));
        assert!(msi_busy("error 0x80070652"));
        assert!(!msi_busy("installer failed with exit code: 1603"));
    }

    #[test]
    fn todas_las_apps_tienen_fuente_o_plan_b() {
        let (mut winget, mut store, mut web) = (0, 0, 0);
        for app in SOFTWARE {
            match Source::for_app(app.id) {
                Some(Source::Winget(_)) => winget += 1,
                Some(Source::Store(id)) => {
                    store += 1;
                    assert!(
                        !id.is_empty() && id.chars().all(|ch| ch.is_ascii_alphanumeric()),
                        "id de Store raro para {}: {}",
                        app.id,
                        id
                    );
                }
                Some(Source::Web(url)) => {
                    web += 1;
                    assert!(
                        url.starts_with("https://"),
                        "URL sin https para {}: {}",
                        app.id,
                        url
                    );
                }
                None => panic!("app sin fuente ni Plan B: {}", app.id),
            }
        }
        assert_eq!(winget + store + web, SOFTWARE.len());
        assert_eq!(store, 4);
        assert_eq!(web, 13);
    }

    #[test]
    fn etapas_de_winget_legibles() {
        let dl = winget_stage(
            "Downloading https://github.com/ip7z/7zip/releases/download/26.06/7z2606-x64.msi",
        )
        .unwrap();
        assert!(dl.contains("7z2606-x64.msi"));
        assert!(winget_stage("Successfully verified installer hash").is_some());
        assert!(
            winget_stage("Starting package install...")
                .unwrap()
                .contains("permisos")
        );
        assert!(winget_stage("This application is licensed to you by its owner.").is_none());
    }
}
