# Full UI translation (English / Bahasa Indonesia) — design

## Intent

The user: "Ya, sesuaikan semuanya berdasarkan bahasa yang dipilih dan pastikan
sesuai dan konsisten." Every screen of KEMXTRI Console follows the language
chosen in Settings → General, with one consistent set of terms. The operators
are Indonesian; English stays the default and the source language.

## Decided with the user

- **Scope: everything the operator reads in the app.** Pages, dialogs, toasts,
  tables, empty states, Help, Settings, and the backend's error messages.
- **Terms: full Indonesian (option 1).** Gelang, Desain, Kanvas, Pratinjau,
  Lembar, Cetak Ulang, and so on. Only abbreviations and names stay
  (KEMXTRI, UID, PDF, PNG, JPG, QR, CSV, XLSX, CMYK). This matches the sidebar,
  which already says Proyek, Riwayat, Registri.

## Proposed and not objected to

- **Printed output does not change with the language.** The "PAGE. n" label,
  file names, and the data file's column headers stay as they are, so a
  reprint is identical to the first print.
- **Numbers and dates follow the language.** id-ID: 10.000, 0,1 mm,
  "24 Nov 2026, 09.05". en: 10,000, 0.1 mm, "24 Nov 2026, 09:05".
- **Launch screen and `routes/__root.tsx` come last.** Another session has
  uncommitted work in them; they are translated only after that work lands.

## Goals

- One dictionary per language. `en` is the key source, `id` is type-checked
  against it, so a missing Indonesian string fails `typecheck`.
- One glossary (below), used by every Indonesian string.
- Switching the language updates the screen in place.

## Non-goals

- More languages; right-to-left; translating user data (project and wristband
  names, column names, values).
- Logs (`kemxtri.log`) stay English: they are for support, not the operator.
- Rust error types do not change shape (see Approaches).

## Anti-goals

- Mixed-language screens in Indonesian mode, or the same English term
  translated two ways.
- Any change to what is printed or written to the data file.

## Approaches (backend error messages)

1. **Error codes from Rust.** Add a code and parameters to every error, regenerate
   the bindings, and translate by code. This is the most structured option, but it
   reshapes the error types of six crates and about 100 call sites.
2. **Translate the English message in the UI (chosen).** The Rust messages are
   already fixed, complete English sentences. The frontend keeps each one as an
   `en` template with `{param}` slots, such as `A wristband named “{name}” already
   exists in this project`, and keeps its `id` counterpart.
   - A failure's message is matched against the templates. The matched slots
     fill the Indonesian text. A slot whose value is itself a known message,
     such as a field label or an inner engine error, is translated too.
   - An unmatched message is shown in English, as today.
   - Rust is not touched, and the Rust tests stay as they are.
   - The cost is a maintenance rule: changing a Rust message means updating its
     template. The rule is written in `lib/i18n/errors` and in the README.

The template match was picked because it needs no backend change for the same
result in the UI. It is the user's call only if they object; the user handed
over the how.

## How it works

- `lib/i18n/{en,id}/<area>.ts` hold the dictionaries by area. Example areas:
  common, nav, dashboard, projects, wristband, artwork, data, canvas,
  generate, history, registry, help, settings, errors, table.
  `lib/i18n/{en,id}.ts` merge them.
- `useT()` returns a translator that stays the same for each language, so it
  can be used in `useMemo` dependencies. It also offers:
  - `t(key, params)` with `{name}` slots;
  - plurals with `{ one, other }` values selected by `Intl.PluralRules`
    (`id` needs no plural forms);
  - `t.rich(key, { tag: (chunk) => node })` for the few sentences with markup
    (Help, confirmations);
  - number, date and size formatters bound to the language (`t.count`,
    `t.date`, `t.dateTime`, `t.bytes`, `t.mm`).
- `translate()` and `currentLanguage()` give the same values outside React,
  for toasts in mutation callbacks.
- Module-level labels become keys:
  - constant arrays (sorts, steps, views) carry `labelKey` instead of a label;
  - table column definitions are built from `t` inside `useMemo`.
- `commandErrorMessage(e)` translates through the error templates.

## Glossary (EN → ID)

| English | Indonesian |
|---|---|
| Project / Projects | Proyek |
| Wristband | Gelang |
| Artwork | Desain |
| Data | Data |
| Row / Column | Baris / Kolom |
| Canvas | Kanvas |
| Element | Elemen |
| Preview | Pratinjau |
| Generate (button, dialog) | Hasilkan |
| Generate run | Proses hasilkan |
| Sheet | Lembar |
| Print / printed | Cetak / dicetak |
| Reprint sheets | Cetak ulang lembar |
| All rows / New rows only / Reprint | Semua baris / Hanya baris baru / Cetak ulang |
| Lock / Locked / Unlock | Kunci / Terkunci / Buka kunci |
| Security cut | Potongan pengaman |
| Fill / Fit | Penuh / Pas |
| Category / Material / Quantity | Kategori / Bahan / Jumlah |
| Create Data / Import data | Buat Data / Impor data |
| UID / Sequential Number / Static | UID / Nomor Urut / Statis |
| Registry / Active / Retired | Registri / Aktif / Nonaktif |
| History / Overview / Dashboard | Riwayat / Ringkasan / Dasbor |
| Help / Settings | Bantuan / Pengaturan |
| Import… / Export… | Impor… / Ekspor… |
| Backup / Back up now / Restore | Cadangan / Cadangkan sekarang / Pulihkan |
| Status: In progress / Ready to export / Exported | Dalam proses / Siap diekspor / Sudah diekspor |
| Save / Cancel / Delete / Edit / Rename | Simpan / Batal / Hapus / Ubah / Ganti nama |
| Copy / Open / Close / Search / Filter | Salin / Buka / Tutup / Cari / Filter |
| Sort by / Columns / Rows per page | Urutkan / Kolom / Baris per halaman |
| Page n of m / selected | Halaman n dari m / dipilih |
| Unsaved changes | Perubahan belum disimpan |
| Something went wrong | Terjadi kesalahan |

Voice: polite and short, no "Anda" where the sentence works without it. Buttons
use a verb first ("Tambah Gelang", "Simpan Kanvas"). Sentence case as in
English.

## Left to the builder

- Exact key names and area split.
- Wording of each string, following the glossary and voice.
- Whether a component takes `t` from `useT()` or a parent; every component
  that renders text or formatted numbers must subscribe through `useT()`.
