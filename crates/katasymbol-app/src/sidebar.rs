//! The design controls on the left.

use crate::style::*;
use crate::{App, Mode, Slot, Target};
use eframe::egui::{self, Color32, RichText, Sense, Stroke};
use katasymbol_core::icons;
use crate::THUMB_LEN;
use katasymbol_core::label::{Category, Frame, FrameStyle};
use katasymbol_core::text::{Align, VAlign};

/// Toggle-style button.
fn toggle(ui: &mut egui::Ui, on: bool, text: &str, tip: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(text).size(15.0)).selected(on).min_size(egui::vec2(34.0, 28.0)))
        .on_hover_text(tip)
        .clicked()
}

/// A labelled slider row with the value shown in mm.
fn mm_slider(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(122.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(122.0);
            ui.label(label);
        });
        ui.add(
            egui::Slider::new(v, range)
                .step_by(1.0)
                .custom_formatter(|v, _| format!("{:.2} mm", v / 8.0).replace('.', ","))
                .custom_parser(|s| s.trim_end_matches("mm").trim().replace(',', ".").parse::<f64>().ok().map(|mm| mm * 8.0)),
        );
    });
}

impl App {
    /// The side panel (wide layout): content tabs over scrolling sections.
    pub fn sidebar(&mut self, ui: &mut egui::Ui) {
        self.mode_tabs(ui);
        ui.add_space(6.0);
        let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]);
        if std::env::var_os("KATASYMBOL_SCREENSHOT_SCROLL").is_some() {
            scroll = scroll.vertical_scroll_offset(560.0);
        }
        scroll.show(ui, |ui| self.sections(ui));
    }

    /// Content type as a segmented control.
    pub fn mode_tabs(&mut self, ui: &mut egui::Ui) {
        ui.columns(3, |cols| {
            for (col, (mode, text)) in cols.iter_mut().zip([
                (Mode::Text, format!("{I_FONT}  Text")),
                (Mode::Image, format!("{I_PICTURE}  Bild")),
                (Mode::Test, format!("{I_GRID}  Test")),
            ]) {
                let b = egui::Button::new(RichText::new(text).size(14.0)).selected(self.design.mode == mode);
                if col.add_sized([col.available_width(), 32.0], b).clicked() {
                    self.design.mode = mode;
                }
            }
        });
    }

    /// All design sections for the current content type.
    pub fn sections(&mut self, ui: &mut egui::Ui) {
        match self.design.mode {
            // The text block itself sits under the label (preview).
            Mode::Text => self.fonts_section(ui),
            Mode::Image => self.image_section(ui),
            Mode::Test => {
                ui.add_space(8.0);
                ui.label("Testmuster: Rahmen, X und Striche alle 5 mm.\nZum Prüfen von Ausrichtung und Dichte.");
                return;
            }
        }
        self.icon_section(ui);
        self.frame_section(ui);
    }

    /// The text fine-tuning, always open (no header to fold it away).
    pub fn text_section(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            let d = &mut self.design;

            ui.horizontal(|ui| {
                if toggle(ui, d.italic, I_ITALIC, "Kursiv") {
                    d.italic = !d.italic;
                }
                ui.separator();
                for (a, icon, tip) in [(Align::Left, I_ALIGN_L, "Links"), (Align::Center, I_ALIGN_C, "Mitte"), (Align::Right, I_ALIGN_R, "Rechts")] {
                    if toggle(ui, d.label.align == a, icon, tip) {
                        d.label.align = a;
                    }
                }
                ui.separator();
                if toggle(ui, d.label.invert, I_ADJUST, "Invertieren: weiß auf schwarz") {
                    d.label.invert = !d.label.invert;
                }
            });

            ui.label(RichText::new("Textbereich fein einstellen").weak());
            // Buttons, not sliders: on phones a slider got moved by scrolling over it.
            let band_mm = katasymbol_core::page::HEAD_DOTS as f32 / 8.0;
            let step = 0.5 / band_mm; // 0.5 mm
            for (name, top) in [("von oben", true), ("bis", false)] {
                ui.horizontal(|ui| {
                    ui.add_sized([62.0, 24.0], egui::Label::new(name));
                    let (lo, hi) = if top { (0.0, d.label.area_to - 0.1) } else { (d.label.area_from + 0.1, 1.0) };
                    let v = if top { &mut d.label.area_from } else { &mut d.label.area_to };
                    if ui.add_enabled(*v - step >= lo - 1e-4, egui::Button::new(I_MINUS)).clicked() {
                        *v = (*v - step).max(lo);
                    }
                    ui.label(RichText::new(format!("{:.1} mm", *v * band_mm).replace('.', ",")).monospace());
                    if ui.add_enabled(*v + step <= hi + 1e-4, egui::Button::new(I_PLUS)).clicked() {
                        *v = (*v + step).min(hi);
                    }
                });
            }
        });
    }

    /// Saved settings ("profiles"): a button per profile showing its last
    /// text – tapping loads it with an empty label; "+ Profil" saves.
    pub fn profiles_block(&mut self, ui: &mut egui::Ui) {
        let mut load = None;
        let mut delete = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(I_BOOKMARK)).on_hover_text("Profile: gespeicherte Druckeinstellungen");
            for p in &self.profiles {
                let on = self.active_profile.as_deref() == Some(p.name.as_str());
                let last: String = p.last.chars().take(14).collect();
                let text = if last.is_empty() { p.name.clone() } else { format!("{}  · {last}", p.name) };
                if ui.add(egui::Button::new(text).selected(on)).on_hover_text("Profil laden – mit leerem Etikett").clicked() {
                    load = Some(p.name.clone());
                }
                if on && ui.small_button(I_TIMES).on_hover_text("Dieses Profil löschen").clicked() {
                    delete = Some(p.name.clone());
                }
            }
            let b = egui::Button::new(format!("{I_PLUS} Profil")).selected(self.profile_entry);
            if ui.add(b).on_hover_text("Die jetzigen Einstellungen als Profil speichern").clicked() {
                self.profile_entry = !self.profile_entry;
                self.profile_name = self.active_profile.clone().unwrap_or_default();
            }
        });
        if let Some(n) = load {
            self.load_profile(&n);
        }
        if let Some(n) = delete {
            self.profiles.retain(|p| p.name != n);
            self.active_profile = None;
        }
        if self.profile_entry {
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 120.0).max(120.0);
                crate::keyboard::text_edit(ui, "profile-name", &mut self.profile_name, false, "Profilname, z. B. Reiter", |t| {
                    egui::TextEdit::singleline(t).desired_width(w)
                });
                let ok = !self.profile_name.trim().is_empty();
                if ui.add_enabled(ok, egui::Button::new(format!("{I_CHECK}  Speichern"))).clicked() {
                    let n = self.profile_name.clone();
                    self.save_profile(&n);
                    self.profile_entry = false;
                }
            });
        }
    }

    /// One or two lines; for two: a field per line, size of line 2, gap.
    pub fn two_line_block(&mut self, ui: &mut egui::Ui) {
        if self.design.mode != Mode::Text {
            return;
        }
        let d = &mut self.design;
        let name = |ui: &mut egui::Ui, n: &str| {
            ui.add_sized([62.0, 24.0], egui::Label::new(RichText::new(n).strong()));
        };
        let two = d.label.text.contains('\n');
        ui.horizontal(|ui| {
            name(ui, "Zeilen");
            if ui.add(egui::Button::new("1 Zeile").selected(!two)).on_hover_text("Alles in einer Zeile").clicked() && two {
                d.label.text = d.label.text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
            }
            if ui.add(egui::Button::new("2 Zeilen").selected(two)).on_hover_text("Zwei Zeilen übereinander").clicked() && !two {
                d.label.text = format!("{}\n", d.label.text.trim());
            }
        });
        if !two {
            return;
        }
        let (mut a, mut b) = match d.label.text.split_once('\n') {
            Some((a, b)) => (a.to_string(), b.replace('\n', " ")),
            None => (d.label.text.clone(), String::new()),
        };
        let (a0, b0) = (a.clone(), b.clone());
        for (key, n, t) in [("line-1", "Zeile 1", &mut a), ("line-2", "Zeile 2", &mut b)] {
            ui.horizontal(|ui| {
                name(ui, n);
                crate::keyboard::text_edit(ui, key, t, false, "Text …", |t| {
                    egui::TextEdit::singleline(t).font(egui::FontId::proportional(16.0)).desired_width(f32::INFINITY)
                });
            });
        }
        if a != a0 || b != b0 {
            d.label.text = format!("{}\n{}", a.replace('\n', " "), b);
        }
        ui.horizontal(|ui| {
            name(ui, "Größe 2");
            for (r, label) in [(1.0, "gleich"), (0.8, "80 %"), (0.6, "60 %")] {
                if ui.add(egui::Button::new(label).selected((d.label.line2_scale - r).abs() < 0.01)).on_hover_text("Größe der zweiten Zeile").clicked() {
                    d.label.line2_scale = r;
                }
            }
        });
        ui.horizontal(|ui| {
            name(ui, "Abstand");
            let g = &mut d.label.line_gap;
            if ui.add_enabled(*g > 0.001, egui::Button::new(I_MINUS)).clicked() {
                *g = (*g - 0.05).max(0.0);
            }
            ui.label(RichText::new(format!("{:.0} %", *g * 100.0)).monospace()).on_hover_text("Abstand zwischen den Zeilen, bezogen auf die Höhe der ersten");
            if ui.add_enabled(*g < 0.6, egui::Button::new(I_PLUS)).clicked() {
                *g = (*g + 0.05).min(0.6);
            }
        });
        ui.separator();
    }

    /// Above the label: the font, and for variable fonts (e.g. Bahnschrift)
    /// width and weight on one row – nothing for other fonts.
    pub fn font_block(&mut self, ui: &mut egui::Ui) {
        if self.design.mode != Mode::Text {
            return;
        }
        let axes = self.font.as_ref().map(|(_, f)| katasymbol_core::text::VariableFont::variations(f)).unwrap_or_default();
        let d = &mut self.design;
        ui.horizontal(|ui| {
            if toggle(ui, d.bold, I_BOLD, "Fett") {
                d.bold = !d.bold;
            }
            let families = &self.fonts.families;
            egui::ComboBox::from_id_salt("family")
                .selected_text(RichText::new(&d.family).strong())
                .width(ui.available_width() - 8.0)
                .height(420.0)
                .show_ui(ui, |ui| {
                    for f in families {
                        ui.selectable_value(&mut d.family, f.clone(), f);
                    }
                });
        });
        let mut any = false;
        ui.horizontal_wrapped(|ui| {
            for (tag, name, tip) in [(b"wdth", "Breite", "Schmaler = kürzere Wörter"), (b"wght", "Dicke", "Strichstärke")] {
                let Some(a) = axes.iter().find(|a| &a.tag == tag) else { continue };
                any = true;
                let v = if tag == b"wdth" { &mut d.stretch } else { &mut d.weight };
                // Without a chosen weight the font is loaded as 400 or 700 (see
                // `Fonts::load_plain`), whatever the axis' own default is.
                let own = if tag == b"wght" { if d.bold { 700.0 } else { 400.0 } } else { a.default_value };
                let cur = if *v > 0.0 { *v } else { f32::clamp(own, a.min_value, a.max_value) };
                let step = if tag == b"wdth" { 5.0 } else { 50.0 };
                ui.label(RichText::new(name).strong()).on_hover_text(tip);
                if ui.add_enabled(cur > a.min_value + 0.01, egui::Button::new(I_MINUS)).clicked() {
                    *v = (cur - step).max(a.min_value);
                }
                if ui.add(egui::Label::new(RichText::new(format!("{cur:.0}")).monospace()).sense(egui::Sense::click()))
                    .on_hover_text("Doppelt tippen: wie in der Schrift vorgesehen")
                    .double_clicked()
                {
                    *v = 0.0;
                }
                if ui.add_enabled(cur < a.max_value - 0.01, egui::Button::new(I_PLUS)).clicked() {
                    *v = (cur + step).min(a.max_value);
                }
                ui.add_space(8.0);
            }
        });
        let _ = any;
    }

    /// Under the label: a text field – only in the desktop program. In the
    /// browser one types straight into the label.
    pub fn text_field(&mut self, ui: &mut egui::Ui) {
        if self.design.mode != Mode::Text || cfg!(target_arch = "wasm32") {
            return;
        }
        let d = &mut self.design;
        ui.horizontal(|ui| {
            ui.label(RichText::new(I_PENCIL).size(15.0)).on_hover_text("Text des Etiketts – antippen zum Ändern");
            crate::keyboard::text_edit(ui, "label-text", &mut d.label.text, true, "Text eingeben … (Enter für neue Zeile)", |t| {
                egui::TextEdit::multiline(t).font(egui::FontId::proportional(17.0)).desired_rows(1).desired_width(f32::INFINITY)
            });
        });
    }

    /// Right under the label: the text and what is changed most often –
    /// size, which part of the band, top/middle/bottom.
    pub fn quick_controls(&mut self, ui: &mut egui::Ui) {
        if self.design.mode != Mode::Text {
            return;
        }
        // Letter height per font pixel for this text: capitals only fill the
        // whole height, with lower case room is kept for descenders.
        let ratio = self
            .font
            .as_ref()
            .map(|(_, f)| {
                let (up, down) = katasymbol_core::text::ink(f, &self.design.label.text, 100.0);
                (up + down) / 100.0
            })
            .filter(|r| *r > 0.1)
            .unwrap_or(0.9);
        let d = &mut self.design;
        let row = |ui: &mut egui::Ui, name: &str| {
            ui.add_sized([62.0, 24.0], egui::Label::new(RichText::new(name).strong()));
        };
        ui.horizontal_wrapped(|ui| {
            row(ui, "Größe");
            let mut auto = d.label.size_px.is_none();
            if toggle(ui, auto, &format!("{I_MAGIC} Auto"), "Schrift automatisch so groß, dass sie den Textbereich oben und unten ausfüllt") {
                auto = !auto;
                d.label.size_px = if auto { None } else { Some(40.0 / ratio) };
            }
            // Letter height in mm (capitals, or capitals + descenders), in 0,5-mm steps.
            if let Some(px) = d.label.size_px {
                let mm = (px * ratio / 8.0 * 2.0).round() / 2.0;
                let set = |mm: f32| Some((mm.clamp(0.5, 12.0) * 8.0) / ratio);
                if ui.add_enabled(mm > 0.5, egui::Button::new(I_MINUS)).clicked() {
                    d.label.size_px = set(mm - 0.5);
                }
                ui.label(RichText::new(format!("{mm:.1} mm").replace('.', ",")).monospace())
                    .on_hover_text("Höhe der Buchstaben (bei Groß-/Kleinschreibung inkl. Unterlängen)");
                if ui.add_enabled(mm < 12.0, egui::Button::new(I_PLUS)).clicked() {
                    d.label.size_px = set(mm + 0.5);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            row(ui, "Teilung");
            const GAP: f32 = 0.0; // the text keeps 0.25 mm from every edge anyway
            let presets = [
                ("Voll", "Text über die ganze Höhe", 0.0, 1.0),
                ("Obere ½", "Reiter: Text nur in der oberen Hälfte", 0.0, 0.5 - GAP),
                ("Untere ½", "Reiter: Text nur in der unteren Hälfte", 0.5 + GAP, 1.0),
            ];
            for (name, tip, a, z) in presets {
                let on = (d.label.area_from - a).abs() < 1e-3 && (d.label.area_to - z).abs() < 1e-3;
                if ui.add(egui::Button::new(name).selected(on)).on_hover_text(tip).clicked() {
                    d.label.area_from = a;
                    d.label.area_to = z;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            row(ui, "Schrift");
            for (v, name, tip) in [
                (VAlign::Top, "Oben", "Text an den oberen Rand des Textbereichs"),
                (VAlign::Center, "Mitte", "Text mittig im Textbereich"),
                (VAlign::Bottom, "Unten", "Text an den unteren Rand des Textbereichs"),
            ] {
                if ui.add(egui::Button::new(name).selected(d.label.valign == v)).on_hover_text(tip).clicked() {
                    d.label.valign = v;
                }
            }
        });
        ui.horizontal(|ui| {
            row(ui, "Richtung");
            for (r, name, tip) in [
                (0u16, "Quer".to_string(), "Text normal längs des Bands"),
                (90, format!("Senkr. {I_ARROW_UP}"), "Senkrecht: Buchstaben aufrecht untereinander – erster Buchstabe am Anfang des Bands"),
                (270, format!("Senkr. {I_ARROW_DOWN}"), "Senkrecht: Buchstaben aufrecht untereinander – erster Buchstabe am Ende des Bands"),
            ] {
                if ui.add(egui::Button::new(name).selected(d.label.rotate == r)).on_hover_text(tip).clicked() {
                    d.label.rotate = r;
                }
            }
        });
    }

    /// Font files of one's own, width and weight of variable fonts, and an
    /// overview of all fonts showing the label's own text.
    fn fonts_section(&mut self, ui: &mut egui::Ui) {
        section(ui, I_FONT, "Schriften", |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("{I_PLUS}  Schrift laden …")).on_hover_text("Eine .ttf- oder .otf-Datei öffnen, z. B. bahnschrift.ttf vom PC").clicked() {
                    self.pick_font(ui.ctx());
                }
                let mut gone = None;
                for f in &self.user_fonts {
                    let stem = f.name.rsplit_once('.').map_or(f.name.as_str(), |(s, _)| s);
                    if ui.small_button(format!("{stem}  {I_TIMES}")).on_hover_text("Diese eigene Schrift nicht mehr speichern").clicked() {
                        gone = Some(f.name.clone());
                    }
                }
                if let Some(n) = gone {
                    self.delete_font(&n);
                }
            });

            let d = &mut self.design;

            // Overview: every font with the label's text (first line).
            let sample: String = {
                let t = d.label.text.lines().next().unwrap_or("").trim();
                let t = if t.is_empty() { "Abc 123" } else { t };
                t.chars().take(24).collect()
            };
            let key = format!("{sample}|{}|{}", d.bold, self.fonts.families.len());
            if self.font_thumbs_key != key {
                self.font_thumbs_key = key;
                self.font_thumbs.clear();
            }
            ui.label(RichText::new("Übersicht – antippen zum Auswählen").weak());
            egui::ScrollArea::vertical().id_salt("font-overview").max_height(320.0).show(ui, |ui| {
                let mut made = 0;
                let families = self.fonts.families.clone();
                for fam in families.iter().take(120) {
                    if !self.font_thumbs.contains_key(fam) {
                        if made >= 6 {
                            ui.ctx().request_repaint();
                            continue;
                        }
                        made += 1;
                        let tex = self.fonts.load(fam, self.design.bold, false).map(|font| {
                            let (w, h) = (300, 40);
                            let gray = katasymbol_core::text::render(&font, &sample, w, h, None);
                            let img = egui::ColorImage::from_gray([w, h], &gray);
                            ui.ctx().load_texture(format!("font-{fam}"), img, egui::TextureOptions::LINEAR)
                        });
                        self.font_thumbs.insert(fam.clone(), tex);
                    }
                    let on = self.design.family == *fam;
                    let clicked = match self.font_thumbs.get(fam) {
                        Some(Some(tex)) => {
                            let r = ui.add(egui::Button::image(egui::Image::new(tex).fit_to_exact_size(egui::vec2(225.0, 30.0))).selected(on));
                            ui.label(RichText::new(fam).small().weak());
                            r.clicked()
                        }
                        // Not loaded yet (extra fonts in the browser come on first use).
                        _ => ui.add(egui::Button::new(format!("{fam}  {I_DOWNLOAD}")).selected(on)).on_hover_text("Wird beim Auswählen geladen").clicked(),
                    };
                    if clicked {
                        self.design.family = fam.clone();
                    }
                }
            });
        });
    }

    fn image_section(&mut self, ui: &mut egui::Ui) {
        section(ui, I_PICTURE, "Bild", |ui| {
            ui.label(RichText::new("Ein eigenes Bild als ganzes Etikett. Neben dem Text: unter Symbole bei „Eigene Bilder“.").weak());
            self.library_grid(ui, self.design.image_id, Target::Content);
            if let Some(id) = self.design.image_id {
                self.image_look(ui, id);
            }
            let d = &mut self.design;
            ui.horizontal(|ui| {
                for (a, icon, tip) in [(Align::Left, I_ALIGN_L, "Links"), (Align::Center, I_ALIGN_C, "Mitte"), (Align::Right, I_ALIGN_R, "Rechts")] {
                    if toggle(ui, d.label.align == a, icon, tip) {
                        d.label.align = a;
                    }
                }
                ui.separator();
                if toggle(ui, d.label.invert, I_ADJUST, "Invertieren: weiß auf schwarz") {
                    d.label.invert = !d.label.invert;
                }
            });
        });
    }

    /// The user's pictures with an "add" button; a click puts one to use
    /// for `target` (or takes it out again), right click deletes.
    fn library_grid(&mut self, ui: &mut egui::Ui, selected: Option<u32>, target: Target) {
        let ctx = ui.ctx().clone();
        let tint = ui.visuals().text_color();
        let items: Vec<(u32, String)> = self.library.images.iter().map(|i| (i.id, i.name.clone())).collect();
        let (mut pick, mut delete) = (None, None);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            let add = egui::Button::new(format!("{I_PLUS}  Bild hinzufügen …")).min_size(egui::vec2(0.0, 38.0));
            if ui.add(add).on_hover_text("PNG, JPEG, GIF, WebP – oder ein Bild ins Fenster ziehen").clicked() {
                self.pick_image(&ctx, target);
            }
            for (id, name) in &items {
                let ch = icons::custom(*id);
                let tex = self.icon_texture(&ctx, ch);
                let a = self.icon_aspect(ch).clamp(0.25, 4.0);
                let size = egui::vec2((30.0 * a).min(90.0), (30.0f32).min(90.0 / a));
                let b = egui::Button::image(egui::Image::new(&tex).fit_to_exact_size(size).tint(tint))
                    .selected(selected == Some(*id))
                    .min_size(egui::vec2(40.0, 38.0));
                let r = ui.add(b).on_hover_text(format!("{name}\nRechtsklick oder lange drücken: löschen"));
                if r.clicked() {
                    pick = Some(*id);
                }
                r.context_menu(|ui| {
                    if ui.button(format!("{I_TIMES}  „{name}“ löschen")).clicked() {
                        delete = Some(*id);
                        ui.close();
                    }
                });
            }
        });
        if items.is_empty() {
            ui.label(RichText::new("Noch keine eigenen Bilder. Sie bleiben gespeichert, bis du sie löschst.").weak().small());
        }
        if let Some(id) = pick {
            if selected == Some(id) {
                match target {
                    Target::Content => self.design.image_id = None,
                    Target::Icon => {
                        if self.slot == Slot::Left { self.design.label.icon_left = None } else { self.design.label.icon_right = None }
                    }
                }
            } else {
                self.use_image(id, target);
            }
        }
        if let Some(id) = delete {
            self.delete_image(id);
        }
    }

    /// How picture `id` prints: threshold or dithered, and how dark.
    fn image_look(&mut self, ui: &mut egui::Ui, id: u32) {
        let Some(img) = self.library.get(id) else { return };
        let (mut threshold, mut dither, name) = (img.threshold, img.dither, img.name.clone());
        ui.horizontal(|ui| {
            let short: String = if name.chars().count() > 20 { name.chars().take(19).chain(['…']).collect() } else { name.clone() };
            ui.label(RichText::new(short).strong()).on_hover_text(&name);
            if toggle(ui, !dither, "Schwarzweiß", "Eine Helligkeitsgrenze: für Zeichnungen, Logos, Text") {
                dither = false;
            }
            if toggle(ui, dither, "Raster", "Grautöne als Punktmuster: für Fotos und schattierte Bilder") {
                dither = true;
            }
        });
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(122.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(122.0);
                ui.label("Schwärzung");
            });
            ui.add(egui::Slider::new(&mut threshold, 1..=254)).on_hover_text("Höher: mehr wird schwarz (Standard 128)");
            if threshold != 128 && ui.small_button(I_UNDO).on_hover_text("Zurück auf 128").clicked() {
                threshold = 128;
            }
        });
        self.library.set_look(id, threshold, dither);
    }

    fn icon_section(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let tint = ui.visuals().text_color();
        section(ui, I_STAR, "Symbole", |ui| {
            // The two slots; the selected one receives clicks in the grid.
            ui.horizontal(|ui| {
                for (slot, name) in [(Slot::Left, "Links"), (Slot::Right, "Rechts")] {
                    let icon = if slot == Slot::Left { self.design.label.icon_left } else { self.design.label.icon_right };
                    ui.vertical(|ui| {
                        let b = match icon {
                            Some(ch) => {
                                let tex = self.icon_texture(&ctx, ch);
                                let a = self.icon_aspect(ch);
                                egui::Button::image(egui::Image::new(&tex).fit_to_exact_size(egui::vec2(34.0 * a.min(2.0), 34.0 / (a / 2.0).max(1.0))).tint(tint))
                            }
                            None => egui::Button::new(RichText::new("–").size(24.0)),
                        };
                        let tip = icon.map_or_else(|| "leer".to_owned(), |ch| self.icon_name(ch));
                        if ui.add(b.selected(self.slot == slot).min_size(egui::vec2(64.0, 50.0))).on_hover_text(format!("{name}: {tip} – unten auswählen")).clicked() {
                            self.slot = slot;
                        }
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(name).small());
                            if icon.is_some() && ui.small_button(I_TIMES).on_hover_text("Entfernen").clicked() {
                                if slot == Slot::Left { self.design.label.icon_left = None } else { self.design.label.icon_right = None }
                            }
                        });
                    });
                }
                let l = &mut self.design.label;
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label("Größe");
                        ui.add(egui::Slider::new(&mut l.icon_scale, 0.4..=1.0).custom_formatter(|v, _| format!("{:.0} %", v * 100.0)));
                    });
                    ui.checkbox(&mut l.separator, "Trennstrich");
                });
            });
            // The user's picture in the selected slot: how it prints.
            let current = if self.slot == Slot::Left { self.design.label.icon_left } else { self.design.label.icon_right };
            if let Some(id) = current.and_then(icons::custom_id) {
                self.image_look(ui, id);
            }
            ui.add_space(4.0);
            crate::keyboard::text_edit(ui, "icon-filter", &mut self.icon_filter, false, "Symbol suchen … (z. B. Schraube, Torx, Herz)", |t| {
                egui::TextEdit::singleline(t).desired_width(f32::INFINITY)
            });
            let filter = self.icon_filter.trim().to_lowercase();
            // Group tabs (hidden while searching).
            if filter.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                    let own = egui::Button::new(RichText::new(format!("{I_PICTURE}  Eigene Bilder")).size(12.5)).selected(self.own_tab).corner_radius(12);
                    if ui.add(own).clicked() {
                        self.own_tab = true;
                    }
                    for (i, g) in self.icon_groups.iter().enumerate() {
                        if ui.add(egui::Button::new(RichText::new(g.name).size(12.5)).selected(!self.own_tab && self.icon_group == i).corner_radius(12)).clicked() {
                            self.icon_group = i;
                            self.own_tab = false;
                        }
                    }
                });
                ui.add_space(2.0);
            }
            if filter.is_empty() && self.own_tab {
                let selected = current.and_then(icons::custom_id);
                self.library_grid(ui, selected, Target::Icon);
                return;
            }
            let shown: Vec<icons::Icon> = if filter.is_empty() {
                self.icon_groups.get(self.icon_group).map(|g| g.icons.clone()).unwrap_or_default()
            } else {
                let mut v: Vec<icons::Icon> = Vec::new();
                for g in &self.icon_groups {
                    let group_hit = g.name.to_lowercase().contains(&filter);
                    for i in &g.icons {
                        if (group_hit || i.name.to_lowercase().contains(&filter)) && !v.iter().any(|x| x.ch == i.ch) {
                            v.push(*i);
                        }
                    }
                }
                v
            };
            if shown.is_empty() {
                ui.label(RichText::new("Kein Symbol gefunden.").weak());
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                for ic in shown {
                    let tex = self.icon_texture(&ctx, ic.ch);
                    let a = icons::aspect(ic.ch);
                    let b = egui::Button::image(egui::Image::new(&tex).fit_to_exact_size(egui::vec2(28.0 * a, 28.0)).tint(tint))
                        .selected(current == Some(ic.ch))
                        .min_size(egui::vec2(40.0, 38.0));
                    if ui.add(b).on_hover_text(ic.name).clicked() {
                        let target = if self.slot == Slot::Left { &mut self.design.label.icon_left } else { &mut self.design.label.icon_right };
                        *target = if *target == Some(ic.ch) { None } else { Some(ic.ch) };
                    }
                }
            });
        });
    }

    fn frame_section(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let thumbs: Vec<_> = self.frame_thumbs(&ctx).to_vec();
        section(ui, I_SQUARE, "Rahmen", |ui| {
            // Category tabs.
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                for cat in Category::ALL {
                    if ui.add(egui::Button::new(RichText::new(cat.name()).size(12.5)).selected(self.frame_cat == cat).corner_radius(12)).clicked() {
                        self.frame_cat = cat;
                    }
                }
            });
            ui.add_space(2.0);
            let f = &mut self.design.label.frame;
            // Gallery of the category's styles.
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                for (style, tex) in FrameStyle::ALL.iter().zip(&thumbs).filter(|(s, _)| s.category() == self.frame_cat) {
                    let size = egui::vec2(100.0, 66.0);
                    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                    let selected = f.style == *style;
                    let v = ui.visuals();
                    let stroke = if selected {
                        Stroke::new(2.0_f32, ACCENT)
                    } else if resp.hovered() {
                        v.widgets.hovered.bg_stroke
                    } else {
                        v.widgets.noninteractive.bg_stroke
                    };
                    let p = ui.painter();
                    p.rect(rect, 6, v.faint_bg_color, stroke, egui::StrokeKind::Inside);
                    let img = egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 6.0), egui::vec2(88.0, 88.0 * 96.0 / THUMB_LEN as f32));
                    p.rect_filled(img, 2, Color32::WHITE);
                    p.image(tex.id(), img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    p.text(
                        egui::pos2(rect.center().x, rect.max.y - 10.0),
                        egui::Align2::CENTER_CENTER,
                        style.name(),
                        egui::FontId::proportional(11.5),
                        if selected { ACCENT } else { v.text_color() },
                    );
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        f.style = *style;
                    }
                }
            });
            if f.style != FrameStyle::None {
                ui.add_space(4.0);
                ui.label(RichText::new(format!("Gewählt: {} ({})", f.style.name(), f.style.category().name())).small().weak());
                mm_slider(ui, "Linienstärke", &mut f.thickness, 1.0..=10.0);
                mm_slider(ui, "Abstand zum Rand", &mut f.margin, 0.0..=16.0);
                mm_slider(ui, "Innenabstand", &mut f.padding, 0.0..=20.0);
                if let Some(name) = f.style.radius_name() {
                    mm_slider(ui, name, &mut f.radius, 0.0..=40.0);
                }
                if ui.button(format!("{I_UNDO}  Werte zurücksetzen")).clicked() {
                    *f = Frame { style: f.style, ..Frame::default() };
                }
            }
        });
    }
}
