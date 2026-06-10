use std::collections::HashMap;
use std::path::Path;
use eframe::egui;
use egui::ColorImage;
use pdfium_render::prelude::*;
use crate::state::ViewerContent;
use super::FileLoader;

// ─── Loader ────────────────────────────────────────────────────────────────────

pub struct PdfLoader;

impl FileLoader for PdfLoader {
    fn supported_extensions(&self) -> &[&str] {
        &["pdf"]
    }

    fn load(&self, path: &Path, _ctx: &egui::Context) -> Result<Box<dyn ViewerContent>, String> {
        // Bind pdfium dynamiquement (cherche pdfium.dll / libpdfium.so dans ./)
        let bindings = Pdfium::bind_to_library(
            Pdfium::pdfium_platform_library_name_at_path("./"),
        )
        .map_err(|_| {
            "pdfium introuvable dans le dossier courant.\n\
             → Télécharger depuis : https://github.com/bblanchon/pdfium-binaries/releases\n\
             → Extraire pdfium.dll (Windows) à côté de l'exécutable."
                .to_string()
        })?;

        let pdfium = Pdfium::new(bindings);

        let doc = pdfium
            .load_pdf_from_file(path, None)
            .map_err(|e| format!("Erreur lecture PDF : {e:?}"))?;

        let page_count = doc.pages().len() as usize;
        let config = PdfRenderConfig::new().set_target_width(1200);

        // Rendre toutes les pages en ColorImage (drop pdfium après — plus de lifetime issue)
        let mut pages: Vec<ColorImage> = Vec::with_capacity(page_count);

        for i in 0..page_count {
            let page = doc
                .pages()
                .get(i as u16)
                .map_err(|e| format!("Page {i} inaccessible : {e:?}"))?;

            let bitmap = page
                .render_with_config(&config)
                .map_err(|e| format!("Erreur rendu page {i} : {e:?}"))?;

            let img  = bitmap.as_image().to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            pages.push(ColorImage::from_rgba_unmultiplied(size, img.as_raw()));
        }

        // pdfium + doc droppés ici → pages est autonome
        Ok(Box::new(PdfContent {
            pages,
            current_page: 0,
            texture_cache: HashMap::new(),
        }))
    }
}

// ─── Content ───────────────────────────────────────────────────────────────────

pub struct PdfContent {
    pages: Vec<ColorImage>,
    current_page: usize,
    // Lazy : la texture GPU est créée au premier affichage de chaque page
    texture_cache: HashMap<usize, egui::TextureHandle>,
}

impl ViewerContent for PdfContent {
    fn page_count(&self) -> usize { self.pages.len() }
    fn current_page(&self) -> usize { self.current_page }

    fn go_to_page(&mut self, page: usize) {
        if page < self.pages.len() {
            self.current_page = page;
        }
    }

    fn show(&mut self, ui: &mut egui::Ui) {
        let page = self.current_page;

        // Création lazy de la texture (évite de tout uploader d'un coup au démarrage)
        if !self.texture_cache.contains_key(&page) {
            let color_image = self.pages[page].clone();
            let texture = ui.ctx().load_texture(
                format!("pdf_page_{page}"),
                color_image,
                egui::TextureOptions::LINEAR,
            );
            self.texture_cache.insert(page, texture);
        }

        let texture   = &self.texture_cache[&page];
        let available = ui.available_size();
        let tex_size  = texture.size_vec2();
        let scale     = (available.x / tex_size.x).min(available.y / tex_size.y).min(1.0);

        ui.centered_and_justified(|ui| {
            ui.image((texture.id(), tex_size * scale));
        });
    }
}
