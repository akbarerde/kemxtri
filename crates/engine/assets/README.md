# Engine assets

Bundled into `kemxtri-engine` with `include_bytes!`, so print output never
depends on what is installed on the PC.

| File                       | Source                                                                                                                                                                                                                                                               | sha256                                                             |
| -------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| `GeistMono-Bold.ttf`       | [Geist v1.9.2](https://github.com/vercel/geist-font/releases/tag/v1.9.2), `geist-font/GeistMono/ttf/`                                                                                                                                                                | `8e4dd6ba6c0d420537f400c64cdc130969ab7a4425bb799aa3e07b961dd3062f` |
| `Geist-Bold.ttf`           | Geist v1.9.2, `geist-font/Geist/ttf/`                                                                                                                                                                                                                                | `1c24df313b8ddc9550e060cfe5321c6374997f2892880af303b5ded45fed2582` |
| `OFL.txt`                  | Geist v1.9.2, `geist-font/OFL.txt` (license of both fonts)                                                                                                                                                                                                           | —                                                                  |
| `sheet-frame.content`      | Reference `Template.pdf`, page content stream (object 10) without its two "PAGE. 1" labels (fill groups 1–12 of 20), `/CS14` → `/CS0`, `/GS11` and `/GS13` → `/GS0`, the `/OC /Pr12 BDC … EMC` wrapper dropped; the engine embeds it once per PDF as the sheet frame | `210d353e80c3817252aa238c6273514bd47ae66a026704a56e54884ec854ae11` |
| `JapanColor2001Coated.icc` | Adobe Japan Color 2001 Coated, extracted from the reference `Artwork.pdf` (object 17); identical in every reference PDF                                                                                                                                              | `842bd0543ab1ddd8fe1dd154a3752b461a1589eb39b37a28dee764a319d7b333` |

The font weights were pinned against the reference samples: GeistMono-Bold
matches the QR and sequential-number glyphs, and Geist-Bold matches the
sheet's "PAGE. n" label, both within 0.001 mm. Do not swap versions without
re-running that comparison.

The frame was checked against `Template.pdf`: every remaining item within
0.001 mm, and the engine's "PAGE. 1" labels within 0.001 mm of the removed
ones.
