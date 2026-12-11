use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText, Stroke, TextStyle};

pub const Background: Color32 = Color32::from_rgb(7, 26, 29);
pub const Card: Color32 = Color32::from_rgb(15, 44, 49);
pub const CardEdge: Color32 = Color32::from_rgb(33, 78, 84);
pub const Field: Color32 = Color32::from_rgb(9, 32, 36);
pub const Cyan: Color32 = Color32::from_rgb(110, 242, 244);
pub const Orange: Color32 = Color32::from_rgb(242, 163, 58);
pub const Yellow: Color32 = Color32::from_rgb(246, 216, 75);
pub const Red: Color32 = Color32::from_rgb(240, 112, 112);
pub const Green: Color32 = Color32::from_rgb(127, 224, 143);
pub const Text: Color32 = Color32::from_rgb(232, 240, 242);
pub const Dim: Color32 = Color32::from_rgb(138, 163, 168);
pub const Blue: Color32 = Color32::from_rgb(58, 86, 200);
pub const Maroon: Color32 = Color32::from_rgb(122, 58, 64);

const TitleFamily: &str = "Title";
const BoldFamily: &str = "Bold";

pub fn apply(Context: &egui::Context) {
    let mut Fonts = FontDefinitions::default();
    Fonts.font_data.insert("poppins".into(), Arc::new(FontData::from_static(include_bytes!("../fonts/Poppins-Black.ttf"))));
    Fonts.font_data.insert("adventor".into(), Arc::new(FontData::from_static(include_bytes!("../fonts/texgyreadventor-regular.otf"))));
    Fonts.font_data.insert("adventor-bold".into(), Arc::new(FontData::from_static(include_bytes!("../fonts/texgyreadventor-bold.otf"))));
    let Fallback = Fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(Body) = Fonts.families.get_mut(&FontFamily::Proportional) {
        Body.insert(0, "adventor".into());
    }
    Fonts.families.insert(FontFamily::Name(TitleFamily.into()), [vec!["poppins".to_string()], Fallback.clone()].concat());
    Fonts.families.insert(FontFamily::Name(BoldFamily.into()), [vec!["adventor-bold".to_string()], Fallback].concat());
    Context.set_fonts(Fonts);
    Context.all_styles_mut(|Style| {
        Style.text_styles = [
            (TextStyle::Heading, FontId::new(24.0, FontFamily::Name(TitleFamily.into()))),
            (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(15.0, FontFamily::Name(BoldFamily.into()))),
            (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.5, FontFamily::Monospace)),
        ]
        .into();
        Style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        Style.spacing.button_padding = egui::vec2(14.0, 7.0);
        Style.spacing.interact_size.y = 30.0;
        let Visuals = &mut Style.visuals;
        *Visuals = egui::Visuals::dark();
        Visuals.override_text_color = Some(Text);
        Visuals.panel_fill = Background;
        Visuals.window_fill = Card;
        Visuals.window_stroke = Stroke::new(1.0, CardEdge);
        Visuals.window_corner_radius = CornerRadius::same(12);
        Visuals.extreme_bg_color = Field;
        Visuals.faint_bg_color = Card;
        Visuals.hyperlink_color = Cyan;
        Visuals.selection.bg_fill = Color32::from_rgb(24, 96, 104);
        Visuals.selection.stroke = Stroke::new(1.0, Cyan);
        for (State, Fill) in [
            (&mut Visuals.widgets.inactive, Color32::from_rgb(24, 62, 68)),
            (&mut Visuals.widgets.hovered, Color32::from_rgb(32, 82, 90)),
            (&mut Visuals.widgets.active, Color32::from_rgb(40, 100, 108)),
            (&mut Visuals.widgets.open, Color32::from_rgb(32, 82, 90)),
        ] {
            State.bg_fill = Fill;
            State.weak_bg_fill = Fill;
            State.corner_radius = CornerRadius::same(8);
            State.bg_stroke = Stroke::NONE;
            State.fg_stroke = Stroke::new(1.5, Text);
        }
        Visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, CardEdge);
        Visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);
    });
}

pub fn title(Value: impl Into<String>, Size: f32) -> RichText {
    RichText::new(Value).family(FontFamily::Name(TitleFamily.into())).size(Size)
}

pub fn bold(Value: impl Into<String>, Size: f32) -> RichText {
    RichText::new(Value).family(FontFamily::Name(BoldFamily.into())).size(Size)
}

pub fn card() -> egui::Frame {
    egui::Frame::new().fill(Card).stroke(Stroke::new(1.0, CardEdge)).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(14))
}

pub fn primary(Label: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(bold(Label, 15.0).color(Color32::WHITE)).fill(Blue).corner_radius(CornerRadius::same(8))
}

pub fn danger(Label: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(bold(Label, 15.0).color(Color32::WHITE)).fill(Maroon).corner_radius(CornerRadius::same(8))
}

pub const WindowRadius: u8 = 16;

pub fn secondary(Label: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(bold(Label, 14.0).color(Text)).fill(Color32::from_rgb(24, 62, 68)).corner_radius(CornerRadius::same(8))
}

pub fn row() -> egui::Frame {
    egui::Frame::new().fill(Card).stroke(Stroke::new(1.0, CardEdge)).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(12, 6))
}

pub fn tab(ui: &mut egui::Ui, Selected: bool, Label: &str) -> bool {
    let Shown = bold(Label.to_uppercase(), 15.0).color(if Selected { Background } else { Text }).extra_letter_spacing(1.0);
    let Fill = if Selected { Cyan } else { Card };
    ui.add(egui::Button::new(Shown).fill(Fill).stroke(Stroke::new(1.0, if Selected { Cyan } else { CardEdge })).corner_radius(CornerRadius::same(18))).clicked()
}

pub fn badge(ui: &mut egui::Ui, Label: &str, Color: Color32) {
    egui::Frame::new().fill(Color.gamma_multiply(0.16)).stroke(Stroke::new(1.0, Color)).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(9, 2)).show(ui, |ui| {
        ui.label(bold(Label, 11.5).color(Color).extra_letter_spacing(1.0));
    });
}

pub fn check(ui: &mut egui::Ui, Ready: bool, Name: &str, Detail: &str, Command: Option<&str>) -> Option<String> {
    let mut Copied = None;
    ui.horizontal_wrapped(|ui| {
        let (Dot, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
        let Center = Dot.center();
        ui.painter().circle_filled(Center, 9.0, if Ready { Green } else { Red });
        let Mark = Stroke::new(2.2, Background);
        if Ready {
            ui.painter().line_segment([Center + egui::vec2(-4.0, 0.5), Center + egui::vec2(-1.0, 3.5)], Mark);
            ui.painter().line_segment([Center + egui::vec2(-1.0, 3.5), Center + egui::vec2(4.5, -3.0)], Mark);
        } else {
            ui.painter().line_segment([Center + egui::vec2(-3.5, -3.5), Center + egui::vec2(3.5, 3.5)], Mark);
            ui.painter().line_segment([Center + egui::vec2(-3.5, 3.5), Center + egui::vec2(3.5, -3.5)], Mark);
        }
        ui.label(bold(Name, 14.5));
        ui.label(RichText::new(Detail).color(Dim));
    });
    if let Some(Command) = Command {
        ui.horizontal(|ui| {
            ui.add_space(30.0);
            ui.label(RichText::new(Command).monospace().color(Yellow));
            if ui.add(secondary("Copy")).clicked() {
                Copied = Some(Command.to_string());
            }
        });
    }
    Copied
}
