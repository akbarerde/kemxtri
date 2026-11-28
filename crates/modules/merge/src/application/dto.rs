//! Data shapes that cross the IPC boundary and are stored as JSON.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::domain::{Align, Color, Element, Font, Kind, Panel, QrCaption, SecurityCut, TextFit};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FontDto {
    GeistMonoBold,
    GeistBold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AlignDto {
    Left,
    Center,
    Right,
}

impl From<FontDto> for Font {
    fn from(font: FontDto) -> Self {
        match font {
            FontDto::GeistMonoBold => Self::GeistMonoBold,
            FontDto::GeistBold => Self::GeistBold,
        }
    }
}

impl From<Font> for FontDto {
    fn from(font: Font) -> Self {
        match font {
            Font::GeistMonoBold => Self::GeistMonoBold,
            Font::GeistBold => Self::GeistBold,
        }
    }
}

impl From<AlignDto> for Align {
    fn from(align: AlignDto) -> Self {
        match align {
            AlignDto::Left => Self::Left,
            AlignDto::Center => Self::Center,
            AlignDto::Right => Self::Right,
        }
    }
}

impl From<Align> for AlignDto {
    fn from(align: Align) -> Self {
        match align {
            Align::Left => Self::Left,
            Align::Center => Self::Center,
            Align::Right => Self::Right,
        }
    }
}

/// What an element shows. QR codes are square.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ElementKindDto {
    #[serde(rename_all = "camelCase")]
    Text {
        font: FontDto,
        size_pt: f64,
        align: AlignDto,
        #[serde(default)]
        fit: Option<TextFitDto>,
    },
    Qr {
        #[serde(default)]
        caption: Option<QrCaptionDto>,
    },
}

/// How text and its background are fitted. Older layouts omit this mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TextFitDto {
    Content,
    Panel,
    FillPanel,
}

/// Caption positions, dimensions and point size per millimetre of QR symbol width.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct QrCaptionDto {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub size_pt: f64,
    pub font: FontDto,
    pub align: AlignDto,
}

/// CMYK percentages, 0 to 100.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
pub struct ColorDto {
    pub c: f64,
    pub m: f64,
    pub y: f64,
    pub k: f64,
}

/// A background behind an element, relative to its box's top-left in
/// the element's own (rotated) frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PanelDto {
    /// Hidden panels keep their dimensions for when they are shown again.
    #[serde(default)]
    pub hidden: bool,
    /// Layouts saved before backgrounds could be colored use CMYK white.
    #[serde(default)]
    pub color: ColorDto,
    pub offset_x_mm: f64,
    pub offset_y_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
}

/// One canvas element. `x_mm`, `y_mm` is the unrotated box's top-left on
/// the wristband (mm, y down); `rotation_deg` is counter-clockwise about
/// the box centre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ElementDto {
    pub id: String,
    /// The data column, matched by name ignoring case.
    pub column: String,
    pub x_mm: f64,
    pub y_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
    pub rotation_deg: f64,
    pub color: ColorDto,
    pub panel: Option<PanelDto>,
    pub kind: ElementKindDto,
    /// Elements sharing this id move as one in the editor; absent in
    /// layouts saved before groups.
    #[serde(default)]
    pub group: Option<String>,
}

/// A wristband's canvas layout.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LayoutDto {
    pub wristband_id: String,
    /// Drawn in this order, after the artwork.
    pub elements: Vec<ElementDto>,
    /// `None` until the layout is first saved.
    pub saved_at_ms: Option<f64>,
}

/// The wristband's security cut, for the presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum CutDto {
    Left,
    Right,
}

impl From<CutDto> for SecurityCut {
    fn from(cut: CutDto) -> Self {
        match cut {
            CutDto::Left => SecurityCut::Left,
            CutDto::Right => SecurityCut::Right,
        }
    }
}

impl From<ColorDto> for Color {
    fn from(c: ColorDto) -> Self {
        Self {
            c: c.c,
            m: c.m,
            y: c.y,
            k: c.k,
        }
    }
}

impl From<Color> for ColorDto {
    fn from(c: Color) -> Self {
        Self {
            c: c.c,
            m: c.m,
            y: c.y,
            k: c.k,
        }
    }
}

impl From<&ElementDto> for Element {
    fn from(e: &ElementDto) -> Self {
        Element {
            id: e.id.clone(),
            column: e.column.clone(),
            x: e.x_mm,
            y: e.y_mm,
            width: e.width_mm,
            height: e.height_mm,
            rotation: e.rotation_deg,
            color: e.color.into(),
            panel: e.panel.as_ref().map(|p| Panel {
                hidden: p.hidden,
                color: p.color.into(),
                offset_x: p.offset_x_mm,
                offset_y: p.offset_y_mm,
                width: p.width_mm,
                height: p.height_mm,
            }),
            kind: match &e.kind {
                ElementKindDto::Text {
                    font,
                    size_pt,
                    align,
                    fit,
                } => Kind::Text {
                    font: (*font).into(),
                    size_pt: *size_pt,
                    align: (*align).into(),
                    fit: fit.map(|mode| match mode {
                        TextFitDto::Content => TextFit::Content,
                        TextFitDto::Panel => TextFit::Panel,
                        TextFitDto::FillPanel => TextFit::FillPanel,
                    }),
                },
                ElementKindDto::Qr { caption } => Kind::Qr {
                    caption: caption.map(|c| QrCaption {
                        x: c.x,
                        y: c.y,
                        width: c.width,
                        height: c.height,
                        size_pt: c.size_pt,
                        font: c.font.into(),
                        align: c.align.into(),
                    }),
                },
            },
            group: e.group.clone(),
        }
    }
}

impl From<Element> for ElementDto {
    fn from(e: Element) -> Self {
        ElementDto {
            id: e.id,
            column: e.column,
            x_mm: e.x,
            y_mm: e.y,
            width_mm: e.width,
            height_mm: e.height,
            rotation_deg: e.rotation,
            color: e.color.into(),
            panel: e.panel.map(|p| PanelDto {
                hidden: p.hidden,
                color: p.color.into(),
                offset_x_mm: p.offset_x,
                offset_y_mm: p.offset_y,
                width_mm: p.width,
                height_mm: p.height,
            }),
            kind: match e.kind {
                Kind::Text {
                    font,
                    size_pt,
                    align,
                    fit,
                } => ElementKindDto::Text {
                    font: font.into(),
                    size_pt,
                    align: align.into(),
                    fit: fit.map(|mode| match mode {
                        TextFit::Content => TextFitDto::Content,
                        TextFit::Panel => TextFitDto::Panel,
                        TextFit::FillPanel => TextFitDto::FillPanel,
                    }),
                },
                Kind::Qr { caption } => ElementKindDto::Qr {
                    caption: caption.map(|c| QrCaptionDto {
                        x: c.x,
                        y: c.y,
                        width: c.width,
                        height: c.height,
                        size_pt: c.size_pt,
                        font: c.font.into(),
                        align: c.align.into(),
                    }),
                },
            },
            group: e.group,
        }
    }
}
