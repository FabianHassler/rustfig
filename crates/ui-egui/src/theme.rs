//! Design tokens: every color the UI uses comes from here.

use egui::Color32;

#[derive(Debug, Clone, Copy)]
pub struct Tokens {
    pub canvas_bg: Color32,
    /// The paper on screen: a little darker than white so the canvas does
    /// not shine (owner 2026-12-31); exports are not affected.
    pub paper: Color32,
    pub page_border: Color32,
    /// The figure's bounding box (plan F11): its frame, and the veil over
    /// what exports cut off outside it.
    pub bounding_box: Color32,
    pub outside_box: Color32,
    pub grid: Color32,
    pub guide: Color32,
    /// The figure's kept guides (Guide mode, V16).
    pub kept_guide: Color32,
    pub handle_fill: Color32,
    pub handle_stroke: Color32,
    /// An object picked for an operation still to finish (Trim's fillet).
    pub picked: Color32,
    pub selection: Color32,
    pub caret: Color32,
    pub icon: Color32,
    pub icon_active: Color32,
    pub tool_active_bg: Color32,
    pub error: Color32,
    /// Warnings in the message history.
    pub warning: Color32,
    pub muted: Color32,
    /// The window's one accent color (V15): the active tab's line, the lit
    /// mouse button, the Edit badge.
    pub accent: Color32,
    /// Orange, only for unsaved changes (the tab's dot).
    pub unsaved: Color32,
    /// The Update mode's mark on an attribute (xfig's red).
    pub update_mark: Color32,
    /// A favorite's filled star.
    pub favorite: Color32,
    /// Figure comments in the file panel.
    pub comment_text: Color32,
    /// Buttons are beveled (the "3D" button style) rather than flat.
    pub bevel: bool,
    /// Button face: top and bottom of the soft shading, hovered, pressed.
    pub face_top: Color32,
    pub face_bottom: Color32,
    pub face_hover: Color32,
    pub face_pressed: Color32,
    /// Bevel edges: outer and inner ring on the lit (top-left) and shaded
    /// (bottom-right) sides.
    pub edge_light: Color32,
    pub edge_light_in: Color32,
    pub edge_dark: Color32,
    pub edge_dark_in: Color32,
    /// Sunken fields (message panel, file name, indicator boxes).
    pub inset_bg: Color32,
}

impl Tokens {
    /// The color a history message is drawn in (`normal` for info).
    pub fn message_color(&self, l: crate::messages::Level, normal: Color32) -> Color32 {
        match l {
            crate::messages::Level::Info => normal,
            crate::messages::Level::Warning => self.warning,
            crate::messages::Level::Error => self.error,
        }
    }

    /// The tint a raster of the drawing is shown with: white becomes the
    /// paper's color, so the canvas is not brighter than the window (owner
    /// 2026-12-31), black stays black; `alpha` as egui's tint.
    pub fn ink(&self, alpha: u8) -> Color32 {
        let k = |c: u8| ((u16::from(c) * u16::from(alpha)) / 255) as u8;
        Color32::from_rgba_premultiplied(k(self.paper.r()), k(self.paper.g()), k(self.paper.b()), alpha)
    }

    /// The mouse-and-keys strip's background: the panel's color with a
    /// little of the accent, so it stands out without a strong color.
    pub fn strip_fill(&self, panel: Color32) -> Color32 {
        panel.lerp_to_gamma(self.accent, 0.12)
    }

    /// The tokens for the current theme and button style (`bevel`: 3D).
    pub fn new(dark: bool, bevel: bool) -> Tokens {
        Tokens {
            bevel,
            ..Tokens::for_dark(dark)
        }
    }

    pub fn for_dark(dark: bool) -> Tokens {
        if dark {
            Tokens {
                canvas_bg: Color32::from_rgb(58, 60, 66),
                paper: Color32::from_gray(218),
                page_border: Color32::from_rgb(110, 160, 230),
                bounding_box: Color32::from_rgb(200, 90, 200),
                outside_box: Color32::from_rgba_unmultiplied(58, 60, 66, 150),
                grid: Color32::from_rgba_unmultiplied(80, 110, 160, 70),
                guide: Color32::from_rgb(230, 80, 60),
                kept_guide: Color32::from_rgb(40, 200, 220),
                handle_fill: Color32::WHITE,
                handle_stroke: Color32::from_rgb(30, 120, 230),
                picked: Color32::from_rgb(235, 90, 40),
                selection: Color32::from_rgb(30, 120, 230),
                caret: Color32::from_rgb(220, 40, 40),
                icon: Color32::from_gray(215),
                icon_active: Color32::WHITE,
                tool_active_bg: Color32::from_rgb(45, 95, 170),
                error: Color32::from_rgb(255, 120, 110),
                warning: Color32::from_rgb(235, 190, 70),
                muted: Color32::from_gray(150),
                accent: Color32::from_rgb(80, 150, 240),
                unsaved: Color32::from_rgb(245, 150, 50),
                update_mark: Color32::from_rgb(235, 70, 60),
                favorite: Color32::from_rgb(240, 185, 50),
                comment_text: Color32::from_rgb(130, 160, 255),
                bevel: true,
                face_top: Color32::from_gray(74),
                face_bottom: Color32::from_gray(58),
                face_hover: Color32::from_gray(84),
                face_pressed: Color32::from_gray(44),
                edge_light: Color32::from_gray(122),
                edge_light_in: Color32::from_gray(94),
                edge_dark: Color32::from_gray(14),
                edge_dark_in: Color32::from_gray(34),
                inset_bg: Color32::from_gray(36),
            }
        } else {
            Tokens {
                canvas_bg: Color32::from_rgb(200, 203, 208),
                paper: Color32::from_gray(242),
                page_border: Color32::from_rgb(70, 130, 220),
                bounding_box: Color32::from_rgb(170, 40, 170),
                outside_box: Color32::from_rgba_unmultiplied(200, 203, 208, 160),
                grid: Color32::from_rgba_unmultiplied(60, 90, 150, 60),
                guide: Color32::from_rgb(220, 60, 40),
                kept_guide: Color32::from_rgb(0, 150, 190),
                handle_fill: Color32::WHITE,
                handle_stroke: Color32::from_rgb(20, 100, 220),
                picked: Color32::from_rgb(220, 70, 20),
                selection: Color32::from_rgb(20, 100, 220),
                caret: Color32::from_rgb(200, 20, 20),
                icon: Color32::from_gray(40),
                icon_active: Color32::WHITE,
                tool_active_bg: Color32::from_rgb(60, 120, 210),
                error: Color32::from_rgb(190, 30, 20),
                warning: Color32::from_rgb(170, 105, 0),
                muted: Color32::from_gray(110),
                accent: Color32::from_rgb(30, 110, 220),
                unsaved: Color32::from_rgb(230, 120, 20),
                update_mark: Color32::from_rgb(220, 30, 30),
                favorite: Color32::from_rgb(235, 170, 20),
                comment_text: Color32::from_rgb(0, 0, 200),
                bevel: true,
                face_top: Color32::from_gray(246),
                face_bottom: Color32::from_gray(224),
                face_hover: Color32::from_gray(252),
                face_pressed: Color32::from_gray(204),
                edge_light: Color32::WHITE,
                edge_light_in: Color32::from_gray(238),
                edge_dark: Color32::from_gray(96),
                edge_dark_in: Color32::from_gray(170),
                inset_bg: Color32::from_gray(250),
            }
        }
    }
}

/// Height of a paper-size list: room for all of xfig's 29 sizes.
pub const PAPER_LIST_HEIGHT: f32 = 640.0;
