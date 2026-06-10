use std::path::Path;
use eframe::egui;
use egui::ColorImage;
use image::DynamicImage;
use crate::ocr::TextLine;
use crate::state::ViewerContent;
use super::FileLoader;

// ─── Loader ────────────────────────────────────────────────────────────────────

pub struct ImageLoader;

impl FileLoader for ImageLoader {
    fn supported_extensions(&self) -> &[&str] {
        &["png", "jpg", "jpeg", "bmp", "gif"]
    }

    fn load(&self, path: &Path, ctx: &egui::Context) -> Result<Box<dyn ViewerContent>, String> {
        let img     = image::open(path).map_err(|e| format!("Impossible de lire l'image : {e}"))?;
        let texture = to_texture(&img, ctx);
        let size    = egui::vec2(img.width() as f32, img.height() as f32);

        Ok(Box::new(ImageContent {
            texture,
            original_size: size,
            raw_image:     Some(img), // conservé jusqu'à l'analyse OCR
            ocr_lines:     None,
            show_overlay:  false,
        }))
    }
}

// ─── Content ───────────────────────────────────────────────────────────────────

pub struct ImageContent {
    texture:       egui::TextureHandle,
    original_size: egui::Vec2,
    raw_image:     Option<DynamicImage>, // None après l'envoi au thread OCR
    ocr_lines:     Option<Vec<TextLine>>,
    show_overlay:  bool,
}

impl ViewerContent for ImageContent {
    fn show(&mut self, ui: &mut egui::Ui) {
        let panel     = ui.available_rect_before_wrap();
        let orig      = self.original_size;
        let scale     = (panel.width() / orig.x).min(panel.height() / orig.y).min(1.0);
        let disp_size = orig * scale;

        // Centrer manuellement — évite les distorsions de centered_and_justified
        let offset   = ((panel.size() - disp_size) * 0.5).max(egui::Vec2::ZERO);
        let img_rect = egui::Rect::from_min_size(panel.min + offset, disp_size);

        // Allouer l'espace + dessiner via painter (rect exact, zéro étirement)
        ui.allocate_rect(img_rect, egui::Sense::hover());
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(self.texture.id(), img_rect, uv, egui::Color32::WHITE);

        if !self.show_overlay { return; }
        let Some(lines) = &self.ocr_lines else { return };
        let sx = img_rect.width()  / self.original_size.x;
        let sy = img_rect.height() / self.original_size.y;

        // Pré-calculer les rects écran une seule fois
        let screen_rects: Vec<egui::Rect> = lines.iter().map(|l| {
            let [x, y, w, h] = l.rect;
            egui::Rect::from_min_size(
                img_rect.min + egui::vec2(x * sx, y * sy),
                egui::vec2(w * sx, h * sy),
            )
        }).collect();

        // Passe 1 — dessin (emprunt immutable du painter, droppé avant la passe 2)
        {
            let painter = ui.painter();
            for rect in &screen_rects {
                painter.rect(
                    *rect, 2.0,
                    egui::Color32::from_rgba_unmultiplied(255, 230, 0, 35),
                    egui::Stroke::new(1.5, egui::Color32::from_rgba_unmultiplied(255, 200, 0, 220)),
                );
            }
        }

        // Pas de tooltip — affichage overlay uniquement
    }

    fn supports_ocr(&self)    -> bool { true }
    fn has_ocr_results(&self) -> bool { self.ocr_lines.is_some() }

    fn take_image_for_ocr(&mut self) -> Option<DynamicImage> {
        self.raw_image.take() // libère la mémoire côté viewer
    }

    fn set_ocr_results(&mut self, lines: Vec<TextLine>) {
        self.ocr_lines   = Some(lines);
        self.show_overlay = true;
    }

    fn toggle_ocr_overlay(&mut self) {
        self.show_overlay = !self.show_overlay;
    }
}

fn to_texture(img: &DynamicImage, ctx: &egui::Context) -> egui::TextureHandle {
    let rgba  = img.to_rgba8();
    let size  = [rgba.width() as usize, rgba.height() as usize];
    let color = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    ctx.load_texture("image", color, egui::TextureOptions::LINEAR)
}
