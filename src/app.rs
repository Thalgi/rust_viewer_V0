use std::sync::{Arc, mpsc::{self, Receiver}};
use eframe::egui;
use crate::ocr::{OcrEngine, TextLine, ocrs_engine::OcrsEngine};
use crate::state::AppState;
use crate::loaders::LoaderRegistry;

// ─── Application ───────────────────────────────────────────────────────────────

pub struct App {
    state:       AppState,
    registry:    LoaderRegistry,
    ocr_engine:  Option<Arc<dyn OcrEngine>>,  // Arc : partageable avec les threads
    ocr_rx:      Option<Receiver<Result<Vec<TextLine>, String>>>,
    ocr_status:  String,
}

impl App {
    pub fn new() -> Self {
        Self {
            state:      AppState::default(),
            registry:   LoaderRegistry::new(),
            ocr_engine: None,
            ocr_rx:     None,
            ocr_status: String::new(),
        }
    }

    fn open_file(&mut self, ctx: &egui::Context) {
        let extensions = self.registry.dialog_extensions();
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Images & PDF", &extensions)
            .pick_file()
        else { return };

        self.ocr_rx     = None;
        self.ocr_status = String::new();

        let path_str = path.display().to_string();
        self.state = match self.registry.load(&path, ctx) {
            Ok(c)  => AppState::Loaded { content: c, path: path_str },
            Err(e) => AppState::Error(e),
        };
    }

    /// Charge les modèles une seule fois (lazy), puis lance l'OCR en background.
    fn start_ocr(&mut self, ctx: &egui::Context) {
        // 1. Charger le moteur si pas encore fait
        if self.ocr_engine.is_none() {
            match OcrsEngine::load(
                std::path::Path::new("models/text-detection.rten"),
                std::path::Path::new("models/text-recognition.rten"),
            ) {
                Ok(e)  => self.ocr_engine = Some(Arc::new(e)),
                Err(e) => { self.ocr_status = format!("⚠ {e}"); return; }
            }
        }

        // 2. Extraire l'image brute du contenu (libère la mémoire dans ImageContent)
        let Some(image) = (if let AppState::Loaded { content, .. } = &mut self.state {
            content.take_image_for_ocr()
        } else { None }) else {
            self.ocr_status = "⚠ Aucune image disponible pour l'OCR".to_string();
            return;
        };

        // 3. Lancer le thread — le moteur est partagé via Arc (zero-copy)
        let engine = Arc::clone(self.ocr_engine.as_ref().unwrap());
        let (tx, rx) = mpsc::channel();
        self.ocr_rx     = Some(rx);
        self.ocr_status = "⏳ Analyse en cours…".to_string();

        std::thread::spawn(move || {
            let _ = tx.send(engine.detect_lines(&image));
        });
        // Déclenche le premier poll 100ms plus tard (sans bloquer le thread UI)
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }

    /// Vérifie si le thread OCR a terminé et applique les résultats.
    fn poll_ocr(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.ocr_rx else { return };

        match rx.try_recv() {
            Ok(Ok(lines)) => {
                if let AppState::Loaded { content, .. } = &mut self.state {
                    content.set_ocr_results(lines);
                }
                self.ocr_status = String::new();
                self.ocr_rx     = None;
            }
            Ok(Err(e)) => {
                self.ocr_status = format!("⚠ {e}");
                self.ocr_rx     = None;
            }
            Err(mpsc::TryRecvError::Empty) => {
                // Vérifie toutes les 100ms — pas besoin de 60fps pour attendre l'OCR
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.ocr_status = "⚠ Thread OCR interrompu".to_string();
                self.ocr_rx     = None;
            }
        }
    }
}

// ─── eframe::App ───────────────────────────────────────────────────────────────

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Polling OCR en début de frame (avant le rendu)
        self.poll_ocr(ctx);

        let mut open_requested  = false;
        let mut page_delta: i32 = 0;
        let mut start_ocr       = false;
        let mut toggle_overlay  = false;
        let ocr_running         = self.ocr_rx.is_some();

        egui::CentralPanel::default().show(ctx, |ui| {
            // ── Barre supérieure ──────────────────────────────────────────────
            ui.horizontal(|ui| {
                ui.heading("Rust Viewer");
                ui.separator();

                if ui.button("📂  Ouvrir").clicked() { open_requested = true; }

                if let AppState::Loaded { content, .. } = &self.state {
                    // Navigation PDF
                    if content.page_count() > 1 {
                        ui.separator();
                        let (page, total) = (content.current_page(), content.page_count());
                        if ui.button("◀").clicked() && page > 0        { page_delta = -1; }
                        ui.label(format!("{} / {}", page + 1, total));
                        if ui.button("▶").clicked() && page + 1 < total { page_delta =  1; }
                    }

                    // OCR
                    if content.supports_ocr() {
                        ui.separator();
                        let btn = ui.add_enabled(
                            !ocr_running,
                            egui::Button::new("🔍  Analyser texte"),
                        );
                        if btn.clicked() { start_ocr = true; }

                        if content.has_ocr_results() {
                            if ui.button("👁  Overlay").clicked() { toggle_overlay = true; }
                        }
                    }
                }
            });

            // Statut OCR (chargement modèles, erreurs…)
            if !self.ocr_status.is_empty() {
                ui.label(egui::RichText::new(&self.ocr_status).small().weak());
            }

            ui.separator();

            // ── Zone principale ───────────────────────────────────────────────
            match &mut self.state {
                AppState::Empty => {
                    ui.centered_and_justified(|ui| {
                        ui.label(egui::RichText::new(
                            "Ouvrez un fichier pour commencer\n(PNG, JPEG, BMP, GIF — ou PDF)"
                        ).size(16.0).weak());
                    });
                }
                AppState::Loaded { content, path } => {
                    ui.label(egui::RichText::new(path.as_str()).small().weak());
                    content.show(ui);
                }
                AppState::Error(msg) => {
                    ui.colored_label(egui::Color32::RED, msg.as_str());
                }
            }
        });

        // ── Appliquer les intentions ──────────────────────────────────────────
        if open_requested  { self.open_file(ctx); }
        if start_ocr       { self.start_ocr(ctx); }
        if toggle_overlay {
            if let AppState::Loaded { content, .. } = &mut self.state {
                content.toggle_ocr_overlay();
            }
        }
        if page_delta != 0 {
            if let AppState::Loaded { content, .. } = &mut self.state {
                let new = content.current_page() as i32 + page_delta;
                content.go_to_page(new as usize);
            }
        }
    }
}
