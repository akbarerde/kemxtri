//! Builds synthetic O-06 calibration files using the Studio imposition and presets.

use std::{env, error::Error, fs, path::Path, sync::Arc};

use kemxtri_engine::{
    artwork::{Artwork, ArtworkFit, PlacedArtwork},
    element::{Element, ElementContent, PanelRect, TextAlign, TextFit, element_shape},
    inspect::inspect_pdf,
    pdf::SlotTransform,
    qr::QrSymbol,
    raster::{HayroRasterizer, Rasterizer},
    sheet::SheetWriter,
    text::FontFace,
    wristband::WristbandScene,
};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_merge::{
    CutDto, Layouts, MIN_QR_MODULE_MM, SLOTS_PER_SHEET, engine_element, sheet_count, slot,
};
use kemxtri_production::sheets_to_reserve;
use rusqlite::Connection;

const BASELINE_ART: &[u8] = include_bytes!("fixtures/f03-01-baseline.png");
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

fn main() -> Result<(), Box<dyn Error>> {
    let output = env::args_os()
        .nth(1)
        .ok_or("provide a new output directory")?;
    let output = Path::new(&output);
    fs::create_dir(output)?;
    fs::write(output.join("baseline-art.png"), BASELINE_ART)?;
    let artwork = Artwork::from_bytes(Arc::new(BASELINE_ART.to_vec()))?;
    let placed = PlacedArtwork {
        artwork: &artwork,
        fit: ArtworkFit::Exact,
    };
    let conn = Connection::open_in_memory()?;
    let layouts = Layouts::new(&conn, &SystemClock);

    assert_eq!(SLOTS_PER_SHEET, 30);
    assert_eq!(
        [sheet_count(3), sheet_count(30), sheet_count(31)],
        [1, 1, 2]
    );
    assert_eq!(sheet_count(31), sheets_to_reserve(31, None));
    assert_eq!(sheets_to_reserve(31, Some(30)), 1);
    for (file, cut, prefix, count) in [
        ("baseline", CutDto::Left, "F01-", 3),
        ("left", CutDto::Left, "CALL", 31),
        ("right", CutDto::Right, "CALR", 31),
    ] {
        let baseline = file == "baseline";
        let rows: Vec<_> = (1..=count)
            .map(|row| {
                if baseline {
                    (format!("{prefix}{row:04}"), format!("{row:04}"))
                } else {
                    (format!("{prefix}{row:010}"), format!("{prefix}{row:06}"))
                }
            })
            .collect();
        let mut writer = SheetWriter::new();
        for (page, chunk) in rows.chunks(SLOTS_PER_SHEET as usize).enumerate() {
            let drawn = chunk
                .iter()
                .enumerate()
                .map(|(position, (uid, number))| {
                    let row = page * SLOTS_PER_SHEET as usize + position + 1;
                    let both = baseline || row == 31 || row.is_multiple_of(4);
                    let qr = both || row % 4 == 3;
                    let numbered = both || row % 4 == 2;
                    let mut elements = Vec::new();
                    if qr {
                        let preset = layouts.qr_panel_preset(cut, "UID");
                        elements.extend(preset.iter().map(|e| engine_element(e, uid)));
                    }
                    if numbered {
                        let preset = layouts.number_panel_preset(cut, qr, "Number", number);
                        elements.push(engine_element(&preset, number));
                    }
                    elements
                })
                .collect::<Vec<_>>();
            let slots = drawn
                .iter()
                .enumerate()
                .map(|(position, elements)| {
                    (
                        transform(position as u32, cut),
                        WristbandScene {
                            artwork: Some(placed),
                            elements,
                        },
                    )
                })
                .collect::<Vec<_>>();
            writer.add_sheet(page as u32 + 1, &slots)?;
        }
        write_sheet(output, file, writer, sheet_count(count) as usize)?;
    }

    let uid = "TEST0000000032";
    let modules = QrSymbol::modules_for(uid)? as f64;
    assert_eq!(modules, 21.0);
    let mut codes = Vec::new();
    let mut fonts = Vec::new();
    for (index, (size, label, points)) in [
        (9.0, "9 mm", 4.0),
        (10.5, "10.5 mm", 5.0),
        (12.0, "12 mm", 6.0),
        (14.0, "14 mm", 7.0),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 10.0 + 53.0 * index as f64;
        let quiet = 4.0 * size / modules;
        assert!(size + 2.0 * quiet <= 20.0);
        let qr = Element {
            content: ElementContent::Qr {
                value: uid,
                caption: None,
            },
            x_mm: x,
            y_mm: (20.0 - size) / 2.0,
            width_mm: size,
            height_mm: size,
            rotation_deg: 0.0,
            cmyk: BLACK,
            panel: Some(PanelRect {
                cmyk: [0.0; 4],
                offset_x_mm: -quiet,
                offset_y_mm: -quiet,
                width_mm: size + 2.0 * quiet,
                height_mm: size + 2.0 * quiet,
            }),
        };
        let module_mm = element_shape(&qr)?
            .qr_module_mm
            .ok_or("missing QR module size")?;
        assert_eq!(module_mm >= MIN_QR_MODULE_MM, index > 0);
        println!("QR {label}: module {module_mm:.3} mm, quiet zone {quiet:.3} mm per side");
        codes.push(qr);
        codes.push(label_at(label, x + 18.0, 6.0, 6.0));
        // Keep each font sample on the light part of the artwork.
        let font_x = x + 10.0;
        fonts.push(label_at(
            ["4 pt", "5 pt", "6 pt", "7 pt"][index],
            font_x,
            3.0,
            6.0,
        ));
        fonts.push(label_at(uid, font_x, 11.0, points));
    }
    let mut writer = SheetWriter::new();
    writer.add_sheet(
        1,
        &[
            (
                transform(0, CutDto::Right),
                WristbandScene {
                    artwork: Some(placed),
                    elements: &codes,
                },
            ),
            (
                transform(1, CutDto::Right),
                WristbandScene {
                    artwork: Some(placed),
                    elements: &fonts,
                },
            ),
        ],
    )?;
    write_sheet(output, "gauges", writer, 1)?;
    Ok(())
}

fn transform(position: u32, cut: CutDto) -> SlotTransform {
    let s = slot(position, cut);
    SlotTransform {
        x_mm: s.x_mm,
        y_mm: s.y_mm,
        rotate_180: s.rotate_180,
    }
}

fn label_at(value: &str, x_mm: f64, y_mm: f64, size_pt: f64) -> Element<'_> {
    Element {
        content: ElementContent::Text {
            value,
            size_pt,
            font: FontFace::GeistMonoBold,
            align: TextAlign::Left,
            fit: TextFit::Advance,
        },
        x_mm,
        y_mm,
        width_mm: 34.0,
        height_mm: 7.0,
        rotation_deg: 0.0,
        cmyk: BLACK,
        panel: None,
    }
}

fn write_sheet(
    output: &Path,
    name: &str,
    writer: SheetWriter,
    pages: usize,
) -> Result<(), Box<dyn Error>> {
    let pdf = writer.finish();
    let facts = inspect_pdf(&pdf)?;
    assert_eq!((facts.page_count, facts.rotation_deg), (pages, 0));
    assert!((facts.trim_width_mm - 455.0).abs() < 0.01);
    assert!((facts.trim_height_mm - 315.0).abs() < 0.01);
    fs::write(output.join(format!("{name}.pdf")), &pdf)?;
    for page in 0..pages {
        let image = HayroRasterizer.render_png(&pdf, page, 1200)?;
        assert_eq!((image.width_px, image.height_px), (1200, 831));
        fs::write(output.join(format!("{name}-{}.png", page + 1)), image.png)?;
    }
    println!("{name}: {pages} page(s), nominal 455 x 315 mm");
    Ok(())
}
