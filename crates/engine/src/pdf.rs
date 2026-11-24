//! CMYK PDF documents: one ICC color space, a fixed graphics state, and
//! artwork embedded once as Form XObjects.

use std::sync::OnceLock;

use hayro_write::{ChunkSettings, ExtractionQuery};
use miniz_oxide::deflate::compress_to_vec_zlib;
use pdf_writer::types::{OverprintMode, RenderingIntent};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref};

use crate::artwork::{Artwork, ArtworkImage, ArtworkPdf, ImageData};
use crate::assets::{JAPAN_COLOR_2001_COATED, SHEET_FRAME};
use crate::error::EngineError;
use crate::wristband::{WristbandScene, draw_wristband};

const PT_PER_MM: f64 = 72.0 / 25.4;
const COMPRESSION: u8 = 6;

/// Millimetres to points.
pub(crate) fn pt(mm: f64) -> f32 {
    (mm * PT_PER_MM) as f32
}

/// The ICC profile, Flate-compressed once per process (~30 ms each time
/// otherwise).
fn compressed_profile() -> &'static [u8] {
    static PROFILE: OnceLock<Vec<u8>> = OnceLock::new();
    PROFILE.get_or_init(|| compress_to_vec_zlib(JAPAN_COLOR_2001_COATED, COMPRESSION))
}

/// Where a wristband goes on a page: the slot's top-left corner in mm, and
/// whether the wristband is turned 180° about the slot center.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotTransform {
    pub x_mm: f64,
    pub y_mm: f64,
    pub rotate_180: bool,
}

/// Builds a PDF page by page.
pub struct DocumentWriter {
    pdf: Pdf,
    next: Ref,
    catalog: Ref,
    page_tree: Ref,
    pages: Vec<Ref>,
    color_space: Ref,
    graphics_state: Ref,
    /// Embedded artwork XObjects, keyed by the `Artwork`'s address.
    artworks: Vec<(usize, Ref)>,
}

impl Default for DocumentWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl DocumentWriter {
    /// Starts a document with the Japan Color 2001 Coated ICCBased space and
    /// the graphics state shared by every page.
    pub fn new() -> DocumentWriter {
        let mut next = Ref::new(1);
        let catalog = next.bump();
        let page_tree = next.bump();
        let icc = next.bump();
        let color_space = next.bump();
        let graphics_state = next.bump();

        let mut pdf = Pdf::new();
        pdf.icc_profile(icc, compressed_profile())
            .n(4)
            .filter(Filter::FlateDecode);
        pdf.color_space(color_space).icc_based(icc);
        pdf.ext_graphics(graphics_state)
            .rendering_intent(RenderingIntent::RelativeColorimetric)
            .overprint(false)
            .overprint_fill(false)
            .overprint_mode(OverprintMode::OverrideAllColorants);

        DocumentWriter {
            pdf,
            next,
            catalog,
            page_tree,
            pages: Vec::new(),
            color_space,
            graphics_state,
            artworks: Vec::new(),
        }
    }

    /// Adds a page of `width_mm` × `height_mm` (TrimBox = MediaBox) drawn by
    /// `draw`.
    pub fn add_page(
        &mut self,
        width_mm: f64,
        height_mm: f64,
        draw: impl FnOnce(&mut Canvas<'_>) -> Result<(), EngineError>,
    ) -> Result<(), EngineError> {
        let mut canvas = Canvas {
            content: Content::new(),
            page_height_pt: pt(height_mm),
            xobjects: Vec::new(),
            writer: self,
        };
        canvas.content.set_parameters(Name(b"GS0"));
        draw(&mut canvas)?;
        let Canvas {
            content, xobjects, ..
        } = canvas;

        let page = self.next.bump();
        let stream = self.next.bump();
        let data = compress_to_vec_zlib(&content.finish(), COMPRESSION);
        self.pdf.stream(stream, &data).filter(Filter::FlateDecode);

        let bounds = Rect::new(0.0, 0.0, pt(width_mm), pt(height_mm));
        let mut writer = self.pdf.page(page);
        writer
            .media_box(bounds)
            .trim_box(bounds)
            .parent(self.page_tree)
            .contents(stream);
        writer
            .group()
            .transparency()
            .pair(Name(b"CS"), self.color_space);
        let mut resources = writer.resources();
        resources
            .color_spaces()
            .pair(Name(b"CS0"), self.color_space)
            .pair(Name(b"DefaultCMYK"), self.color_space);
        resources
            .ext_g_states()
            .pair(Name(b"GS0"), self.graphics_state);
        let mut x_objects = resources.x_objects();
        for (name, reference) in &xobjects {
            x_objects.pair(Name(name.as_bytes()), *reference);
        }
        x_objects.finish();
        resources.finish();
        writer.finish();
        self.pages.push(page);
        Ok(())
    }

    /// Writes the page tree and returns the PDF bytes.
    pub fn finish(mut self) -> Vec<u8> {
        self.pdf.catalog(self.catalog).pages(self.page_tree);
        self.pdf
            .pages(self.page_tree)
            .kids(self.pages.iter().copied())
            .count(self.pages.len() as i32);
        self.pdf.finish()
    }

    /// The sheet frame as a form XObject (`width_mm` × `height_mm`) on the
    /// document's color space and graphics state.
    pub(crate) fn frame_xobject(&mut self, width_mm: f64, height_mm: f64) -> Ref {
        let reference = self.next.bump();
        let data = compress_to_vec_zlib(SHEET_FRAME, COMPRESSION);
        let mut form = self.pdf.form_xobject(reference, &data);
        form.filter(Filter::FlateDecode);
        form.bbox(Rect::new(0.0, 0.0, pt(width_mm), pt(height_mm)));
        let mut resources = form.resources();
        resources
            .color_spaces()
            .pair(Name(b"CS0"), self.color_space);
        resources
            .ext_g_states()
            .pair(Name(b"GS0"), self.graphics_state);
        resources.finish();
        form.finish();
        reference
    }

    /// The XObject of `artwork`, embedding it on first use.
    fn artwork_xobject(&mut self, artwork: &Artwork) -> Result<Ref, EngineError> {
        let key = std::ptr::from_ref(artwork) as usize;
        if let Some((_, reference)) = self.artworks.iter().find(|(k, _)| *k == key) {
            return Ok(*reference);
        }
        let reference = match artwork {
            Artwork::Pdf(pdf) => self.pdf_xobject(pdf)?,
            Artwork::Image(image) => self.image_xobject(image),
        };
        self.artworks.push((key, reference));
        Ok(reference)
    }

    /// An image XObject (unit square): JPEG passed through as DCT, raw
    /// samples Flate-compressed, alpha as a soft mask.
    fn image_xobject(&mut self, image: &ArtworkImage) -> Ref {
        let reference = self.next.bump();
        let (width, height) = (image.width_px as i32, image.height_px as i32);
        match &image.data {
            ImageData::Jpeg {
                bytes,
                components,
                inverted,
            } => {
                let mut xobject = self.pdf.image_xobject(reference, bytes);
                xobject.filter(Filter::DctDecode);
                xobject.width(width).height(height).bits_per_component(8);
                match components {
                    1 => xobject.color_space().device_gray(),
                    3 => xobject.color_space().device_rgb(),
                    _ => xobject.color_space().device_cmyk(),
                };
                if *inverted {
                    xobject.decode([1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0]);
                }
            }
            ImageData::Raw {
                samples,
                components,
                alpha,
            } => {
                let mask = alpha.as_ref().map(|alpha| {
                    let mask = self.next.bump();
                    let data = compress_to_vec_zlib(alpha, COMPRESSION);
                    let mut xobject = self.pdf.image_xobject(mask, &data);
                    xobject.filter(Filter::FlateDecode);
                    xobject.width(width).height(height).bits_per_component(8);
                    xobject.color_space().device_gray();
                    mask
                });
                let data = compress_to_vec_zlib(samples, COMPRESSION);
                let mut xobject = self.pdf.image_xobject(reference, &data);
                xobject.filter(Filter::FlateDecode);
                xobject.width(width).height(height).bits_per_component(8);
                if *components == 1 {
                    xobject.color_space().device_gray();
                } else {
                    xobject.color_space().device_rgb();
                }
                if let Some(mask) = mask {
                    xobject.s_mask(mask);
                }
            }
        }
        reference
    }

    /// Page 1 of `artwork` as a form XObject. Its transparency group uses
    /// the document's CMYK space, never RGB.
    fn pdf_xobject(&mut self, artwork: &ArtworkPdf) -> Result<Ref, EngineError> {
        let color_space = self.color_space;
        let mut next = self.next;
        let extracted = hayro_write::extract(
            &artwork.pdf,
            Box::new(|| next.bump()),
            ChunkSettings::default(),
            |group| {
                group.insert(Name(b"CS")).primitive(color_space);
            },
            &[ExtractionQuery::new_xobject(0)],
        )
        .map_err(|e| EngineError::Write(format!("{e:?}")))?;
        self.next = next;
        let reference = extracted
            .root_refs
            .first()
            .copied()
            .ok_or(EngineError::NoPages)?
            .map_err(|e| EngineError::Write(format!("{e:?}")))?;
        self.pdf.extend(&extracted.chunk);
        Ok(reference)
    }
}

/// The content of one page being drawn.
pub struct Canvas<'w> {
    pub(crate) content: Content,
    pub(crate) page_height_pt: f32,
    xobjects: Vec<(String, Ref)>,
    writer: &'w mut DocumentWriter,
}

impl Canvas<'_> {
    /// Draws one wristband into `slot`.
    pub fn draw_wristband(
        &mut self,
        scene: &WristbandScene<'_>,
        slot: SlotTransform,
    ) -> Result<(), EngineError> {
        draw_wristband(self, scene, slot)
    }

    /// The resource name of `artwork`'s XObject on this page.
    pub(crate) fn artwork_name(&mut self, artwork: &Artwork) -> Result<String, EngineError> {
        let reference = self.writer.artwork_xobject(artwork)?;
        if let Some((name, _)) = self.xobjects.iter().find(|(_, r)| *r == reference) {
            return Ok(name.clone());
        }
        let name = format!("Art{}", self.xobjects.len());
        self.xobjects.push((name.clone(), reference));
        Ok(name)
    }

    /// Draws the form XObject `reference` at the page origin.
    pub(crate) fn draw_form(&mut self, reference: Ref) {
        let name = match self.xobjects.iter().find(|(_, r)| *r == reference) {
            Some((name, _)) => name.clone(),
            None => {
                let name = format!("Fm{}", self.xobjects.len());
                self.xobjects.push((name.clone(), reference));
                name
            }
        };
        self.content.x_object(Name(name.as_bytes()));
    }

    /// Selects the CMYK fill color on the page's ICCBased space.
    pub(crate) fn set_cmyk(&mut self, cmyk: [f32; 4]) {
        self.content.set_fill_color_space(Name(b"CS0"));
        self.content.set_fill_color(cmyk);
    }
}
